//! The materials of the project (4.6): given by name, made and changed by call, and the window that a hand has for them.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use crate::rig::line::ludwig;
use ludwig_book::json::{self, Value};
use ludwig_book::matter::MadeOf;
use ludwig_book::model::Part;
use ludwig_material::catalogue::Material;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|p| p.summary(row, "frame")).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let said = propose(r, row, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn part<'a>(r: &'a Rig, name: &str) -> &'a Part {
    r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name == name).unwrap()
}

/// What the part is of, as a person asks for it.
fn of(r: &Rig, name: &str) -> Option<String> {
    let made = part(r, name).def.about.material.as_ref()?;
    made.name(r.pad.book()).map(str::to_owned)
}

/// A post in three places and a slab, in 3D.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (x, name) in [(3000, "Post"), (9000, "Slab")] {
        call(&mut r, "circle", &format!(r#"{{"center":[{x},0],"radius":50}}"#));
        let round = r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().meta.id.clone();
        call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"holes":[],"name":"{name}"}}"#));
    }
    let post = part(&r, "Post").id().0;
    call(&mut r, "array", &format!(r#"{{"part":"{post}","columns":3,"rows":1,"spacing":[1000,0]}}"#));
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_3d();
    r
}

fn pick(r: &mut Rig, name: &str, place: u32, more: bool) {
    let id = part(r, name).id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{id}","place":{place},"shift":{more}}}"#));
}

fn window(r: &Rig) -> Option<Value> {
    json::parse(&json::to_string(&r.pad.chrome())).unwrap().get("materials").cloned()
}

/// Each row of the window: its name, how many solids are of it, and whether all that is picked is.
fn rows(r: &Rig) -> Vec<(String, u64, bool)> {
    let told = window(r).unwrap();
    let own = told.get("own").and_then(Value::as_array).unwrap();
    let one = |m: &Value| {
        let held = matches!(m.get("held"), Some(Value::Bool(true)));
        let Some(&Value::Uint(solids)) = m.get("solids") else { panic!("no count: {m:?}") };
        (m.get("name").and_then(Value::as_str).unwrap().to_owned(), solids, held)
    };
    own.iter().map(one).collect()
}

#[test]
fn a_part_is_given_a_material_of_the_library_by_its_name_and_the_project_has_it_then() {
    let mut r = rig();
    let said = call(&mut r, "describe", r#"{"parts":["Post"],"material":"oak"}"#);
    assert!(said.contains("makes the material Oak"), "{said}");
    assert_eq!(of(&r, "Post").as_deref(), Some("Oak"));
    call(&mut r, "describe", r#"{"parts":["Slab"],"material":"Oak"}"#);
    assert_eq!(r.pad.book().live_materials().count(), 1, "the second one finds it");
    assert_eq!(part(&r, "Slab").def.about.material, part(&r, "Post").def.about.material);

    call(&mut r, "describe", r#"{"parts":["Slab"],"material":"LW-RC"}"#);
    assert_eq!(part(&r, "Slab").def.about.material, Some(MadeOf::Kind(Material::ReinforcedConcrete)));
    let why = propose(&mut r, "describe", r#"{"parts":["Slab"],"material":"Jelly"}"#).unwrap_err();
    assert!(["Jelly", "Oak", "Clear glass", "LW-GLASS"].iter().all(|w| why.contains(w)), "{why}");
}

#[test]
fn a_material_is_made_changed_and_removed_by_its_row() {
    let mut r = rig();
    call(&mut r, "material", r##"{"material":"Larch","made_as":"LW-TIMBER","colour":"#c89b6a","gloss":0.2}"##);
    call(&mut r, "describe", r#"{"parts":["Post"],"material":"Larch"}"#);
    let larch = |r: &Rig| r.pad.book().live_materials().next().unwrap().def.clone();
    assert_eq!(
        (larch(&r).kind, larch(&r).look.colour, larch(&r).look.gloss),
        (Material::TimberEndGrain, 0xc8_9b6a, 0.2)
    );

    call(&mut r, "material", r#"{"material":"larch","clear":0.5,"rename":"Old larch"}"#);
    assert_eq!(of(&r, "Post").as_deref(), Some("Old larch"), "all that is of it follows");
    assert_eq!((larch(&r).look.colour, larch(&r).look.clear), (0xc8_9b6a, 0.5), "what is not said stays");

    for (args, why) in [
        (r#"{"material":"Old larch","remove":true}"#, "another one first"),
        (r#"{"material":"Ice"}"#, "made_as"),
        (r#"{"material":"Old larch","clear":1}"#, "clear"),
        (r#"{"material":"Old larch","remove":true,"clear":0.1}"#, "alone"),
    ] {
        let said = propose(&mut r, "material", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
    call(&mut r, "describe", r#"{"parts":["Post"],"material":null}"#);
    let said = propose(&mut r, "material", r#"{"material":"Old larch","remove":true}"#).unwrap();
    let asked = r.pad.proposal().unwrap();
    assert!(asked.deletes() && said.contains("removes a material"), "a person says yes to it first: {said}");
    let id = asked.id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    assert_eq!((of(&r, "Post"), r.pad.book().live_materials().count()), (None, 0));
}

#[test]
fn a_new_material_begins_as_another_and_stays_itself() {
    let mut r = rig();
    call(&mut r, "material", r##"{"material":"Larch","made_as":"LW-TIMBER","colour":"#c89b6a","gloss":0.2}"##);
    call(&mut r, "material", r##"{"material":"Dark larch","like":"larch","colour":"#6a4b2a"}"##);
    call(&mut r, "material", r##"{"material":"Larch","gloss":0.9}"##);
    let dark = r.pad.book().matter_named("Dark larch", None).unwrap().def.clone();
    assert_eq!((dark.kind, dark.look.colour, dark.look.gloss), (Material::TimberEndGrain, 0x6a_4b2a, 0.2));

    for (args, why) in [
        (r#"{"material":"Larch","like":"Dark larch"}"#, "already"),
        (r#"{"material":"Elm","like":"Ice"}"#, "no material is called Ice"),
        (r#"{"material":"Larch","remove":true,"like":"Dark larch"}"#, "alone"),
    ] {
        let said = propose(&mut r, "material", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}

/// A solid, one of its places that differs, and a type for the next solid: none of them keeps the old one.
#[test]
fn one_material_is_put_wherever_another_is_in_one_step() {
    let mut r = rig();
    call(&mut r, "describe", r#"{"parts":["Slab"],"material":"Oak"}"#);
    call(&mut r, "describe", r#"{"parts":["Post"],"material":"LW-CONCRETE"}"#);
    let post = part(&r, "Post").id().0;
    call(&mut r, "describe", &format!(r#"{{"part":"{post}","place":1,"material":"Oak"}}"#));
    let oak = r.pad.book().matter_named("Oak", None).unwrap().id();

    let said = call(&mut r, "material", r#"{"material":"Copper","replaces":"Oak"}"#);
    assert!(said.contains("2 solids"), "{said}");
    assert_eq!(of(&r, "Slab").as_deref(), Some("Copper"), "the library's comes along");
    let book = r.pad.book();
    assert!(!book.uses(&oak) && book.matter(&oak).is_some_and(|m| !m.meta.deleted), "the old one is free, and stays");
    let copper = MadeOf::Own(book.matter_named("Copper", None).unwrap().id());
    let of_post = &part(&r, "Post").def;
    assert_eq!(of_post.about.material, Some(Material::Concrete.into()), "what was of something else is as it was");
    assert_eq!(of_post.places.iter().filter(|p| p.about.material.as_ref() == Some(&copper)).count(), 1);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(of(&r, "Slab").as_deref(), Some("Oak"), "one step to undo");

    // A kind alone gives way too; what nothing is of says so.
    call(&mut r, "material", r#"{"material":"Rough concrete","replaces":"LW-CONCRETE"}"#);
    assert_eq!(of(&r, "Post").as_deref(), Some("Rough concrete"));
    for (args, why) in [
        (r#"{"material":"Oak","replaces":"LW-CONCRETE"}"#, "nothing is of"),
        (r#"{"material":"Oak","replaces":"oak"}"#, "itself"),
        (r#"{"material":"Oak","replaces":"Ice"}"#, "no material is called Ice"),
    ] {
        let said = propose(&mut r, "material", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}

#[test]
fn the_window_lists_what_the_solids_are_of_and_gives_it_to_what_is_picked() {
    let mut r = rig();
    assert_eq!(window(&r), None);
    r.cmd(r#"{"do":"run","id":"material"}"#);
    assert_eq!(rows(&r), []);
    call(&mut r, "describe", r#"{"parts":["Post"],"material":"Oak"}"#);
    call(&mut r, "describe", r#"{"parts":["Slab"],"material":"LW-RC"}"#);
    assert_eq!(rows(&r), [("Oak".into(), 3, false), ("Reinforced concrete".into(), 1, false)]);
    let library = |r: &Rig| window(r).unwrap().get("library").and_then(Value::as_array).unwrap().len();
    assert_eq!(library(&r), 24, "the library's others");

    pick(&mut r, "Post", 1, false);
    assert_eq!(rows(&r), [("Oak".into(), 3, true), ("Reinforced concrete".into(), 1, false)]);
    let oak = part(&r, "Post").def.about.material.clone().unwrap().id().to_owned();
    r.cmd(&format!(r#"{{"do":"light_of","material":"{oak}"}}"#));
    assert_eq!(r.pad.chrome().looked.len(), 3);
    call(&mut r, "describe", r#"{"parts":["Slab"],"material":"Oak"}"#);
    assert_eq!(r.pad.chrome().looked.len(), 4, "what is given it later lights up too");
    r.cmd(r#"{"do":"light_of"}"#);
    assert!(r.pad.chrome().looked.is_empty());

    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    assert_eq!(window(&r), None, "a sketch has no materials");
    r.in_3d();
    r.cmd(r#"{"do":"run","id":"material"}"#);
    assert_eq!(window(&r), None, "its key again shuts it");
}

/// Each call of a window reads what the one before made: the library's is made once, and two places of one part both keep theirs.
#[test]
fn two_places_of_one_solid_are_given_a_new_material_in_one_step() {
    let mut r = rig();
    let post = part(&r, "Post").id().0;
    let at = |place: u32| format!(r#"{{"part":"{post}","place":{place},"material":"Slate"}}"#);
    r.cmd(&format!(r#"{{"do":"row","id":"describe","sheet":"frame","args":[{},{}]}}"#, at(0), at(2)));
    let named =
        |r: &Rig| -> Vec<bool> { part(r, "Post").def.places.iter().map(|p| p.about.material.is_some()).collect() };
    assert_eq!(named(&r), [true, false, true]);
    assert_eq!(r.pad.book().live_materials().count(), 1);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((named(&r), r.pad.book().live_materials().count()), (vec![false; 3], 0), "one step");
}

/// Its key opens and shuts the window in 2D and in 3D; a sketch has no materials, and none wait there for the next mode.
#[test]
fn its_key_opens_the_window_where_there_are_solids() {
    for mode in Mode::ALL {
        let mut r = ludwig(mode);
        let keys = r.pad.chrome().keys;
        let of: Vec<&str> = keys.iter().filter(|k| k.chord == "primary+5").map(|k| k.id).collect();
        let sketch = mode == Mode::Sketch;
        assert!(of == ["material"] || sketch, "{}: {of:?}", mode.name());
        r.cmd(r#"{"do":"run","id":"material"}"#);
        assert_eq!(window(&r).is_some(), !sketch, "{}", mode.name());
        if sketch {
            r.in_2d();
        } else {
            r.cmd(r#"{"do":"run","id":"material"}"#);
        }
        assert!(window(&r).is_none(), "{}", mode.name());
    }
}
