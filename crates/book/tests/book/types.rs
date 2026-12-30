//! A size kept for the next part never changes the parts that stand.
use super::parts::{frame, pid, scene, st};
use ludwig_book::about::Role;
use ludwig_book::edit::{Edit, commit, redo, undo};
use ludwig_book::model::Book;
use ludwig_book::types::{Size, TypeDef, TypeId};
use ludwig_material::catalogue::Material;

fn wall(thickness: f64) -> TypeDef {
    TypeDef {
        name: "Outside".into(),
        size: Size::Wall { thickness, height: 2700.0 },
        material: Some(Material::Concrete.into()),
        layer: None,
    }
}

#[test]
fn the_next_size_is_kept_with_the_project_and_the_wall_keeps_its_inputs() {
    let (mut book, mut history) = scene();
    let old = book.to_json();
    assert!(!old.contains("part_types"));
    assert_eq!(Book::from_json(&old).unwrap().to_json(), old);
    let id = TypeId("outside".into());
    let mut def = frame();
    def.about.part_type = Some(id.clone());
    def.about.role = Some(Role::Wall);
    def.how = ludwig_book::part::How::Depth(2700.);
    let part = Edit::AddPart { id: pid("wall"), def: def.clone() };
    assert!(commit(&mut book, &mut history, vec![part.clone()], st(2)).is_err());
    let add = Edit::AddType { id: id.clone(), def: wall(200.) };
    commit(&mut book, &mut history, vec![add, part], st(3)).unwrap();
    let before = book.part(&pid("wall")).unwrap().clone();
    let change = Edit::SetType { id: id.clone(), def: wall(240.) };
    commit(&mut book, &mut history, vec![change], st(4)).unwrap();
    let saved = book.to_json();
    let dangling = saved.replace(r#""part_type":"outside""#, r#""part_type":"unknown""#);
    assert!(Book::from_json(&dangling).is_err());
    let reopened = Book::from_json(&saved).unwrap();
    assert_eq!(reopened.part(&pid("wall")), Some(&before));
    assert_eq!(reopened.part_type(&id).unwrap().def, wall(240.));
    assert_eq!(reopened, book);
    assert!(undo(&mut book, &mut history, st(5)));
    assert_eq!(book.part_type(&id).unwrap().def, wall(200.));
    assert!(undo(&mut book, &mut history, st(6)));
    assert!(book.part_type(&id).unwrap().meta.deleted);
    assert!(redo(&mut book, &mut history, st(7)));
    assert_eq!(book.part(&pid("wall")).unwrap().def, def);
}

#[test]
fn the_book_refuses_an_invalid_size_or_a_change_of_role() {
    let (mut book, mut h) = scene();
    let id = TypeId("t".into());
    let add = |def| Edit::AddType { id: id.clone(), def };
    let old = book.clone();
    for size in [0., -50., f64::INFINITY, f64::NAN] {
        assert!(commit(&mut book, &mut h, vec![add(wall(size))], st(2)).is_err());
        assert_eq!(book, old);
    }
    commit(&mut book, &mut h, vec![add(wall(200.))], st(3)).unwrap();
    let change = TypeDef { size: Size::Slab { thickness: 200. }, ..wall(200.) };
    assert!(commit(&mut book, &mut h, vec![Edit::SetType { id: id.clone(), def: change }], st(4)).is_err());
    assert_eq!(book.part_type(&id).unwrap().def, wall(200.));
}

#[test]
fn all_six_profiles_round_trip_and_merge_with_their_own_ids() {
    use ludwig_book::edit::merge;
    let (mut book, mut history) = scene();
    let mut peer = book.clone();
    let sizes = [
        Size::Wall { thickness: 200., height: 2700. },
        Size::Slab { thickness: 180. },
        Size::Column { width: 300., depth: 200. },
        Size::Beam { width: 200., height: 400. },
        Size::Roof { thickness: 300. },
        Size::Finish { thickness: 12. },
    ];
    let types = sizes
        .iter()
        .enumerate()
        .map(|(i, &size)| {
            let def = TypeDef { name: format!("Type {i}"), size, ..wall(200.) };
            Edit::AddType { id: TypeId(format!("id{i}")), def }
        })
        .collect();
    commit(&mut book, &mut history, types, st(2)).unwrap();
    let file = book.to_json();
    assert_eq!(Book::from_json(&file).unwrap(), book);
    assert_eq!(merge(&mut peer, &book), sizes.len());
    assert_eq!(merge(&mut peer, &book), 0);
    assert_eq!(peer, book);
    assert!(Book::from_json(&file.replace("id1", "id0")).is_err());
    assert!(Book::from_json(&file.replace("\"width\":300.0", "\"width\":0.0")).is_err());
}
