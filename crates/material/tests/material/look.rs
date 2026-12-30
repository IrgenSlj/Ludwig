//! The library of materials, and how each kind looks.

use ludwig_material::catalogue::Material;
use ludwig_material::look::{LIBRARY, known_as};

#[test]
fn the_library_has_each_name_once_and_no_look_that_cannot_be() {
    for (i, k) in LIBRARY.iter().enumerate() {
        assert_eq!(known_as(&k.name.to_uppercase()), Some(k));
        assert!(LIBRARY[..i].iter().all(|other| !other.name.eq_ignore_ascii_case(k.name)), "{}", k.name);
        assert!(!Material::ALL.iter().any(|m| m.name() == k.name || m.description() == k.name), "{}", k.name);
    }
    for look in LIBRARY.iter().map(|k| k.look).chain(Material::ALL.map(Material::look)) {
        assert!(look.colour <= 0xff_ffff && (0.0..=1.0).contains(&look.gloss) && (0.0..1.0).contains(&look.clear));
    }
    // What is of glass is seen through, and nothing else is.
    assert!(LIBRARY.iter().all(|k| k.kind.clear() == (k.look.clear > 0.0)));
    assert!(Material::ALL.iter().all(|m| m.clear() == (m.look().clear > 0.0)));
}
