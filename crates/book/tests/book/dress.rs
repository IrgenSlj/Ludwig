//! What the solids are dressed in where 3D shows them (V153): a style for a view, and a tone for each place of a part.

use crate::facts::columns;
use crate::parts::{pid, st};
use ludwig_book::dress::{Dress, Style, THIN, Tone, labels};
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::facts::Fact;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Book, PlaceId};
use ludwig_book::pen::Colour;
use ludwig_book::shine::{Kind, Shine};
use ludwig_material::catalogue::Material;

fn by(name: &str) -> Dress {
    Dress { style: Style::Element, by: Fact::named(name), ..Dress::default() }
}

fn tones(book: &Book, part: &str, dress: &Dress) -> Vec<Tone> {
    dress.tones(book, book.part(&pid(part)).unwrap(), &dress.key(book))
}

/// The third column says another material and another rating than the rest.
#[test]
fn elements_are_coloured_by_any_fact_of_them_and_a_place_by_its_own() {
    let book = columns();
    let read = |dress: &Dress| -> Vec<String> {
        dress.key(&book).iter().map(|(said, _)| dress.by.read(&book, said)).collect()
    };
    assert_eq!(read(&by("role")), ["column", "door"]);
    assert_eq!(read(&by("material")).len(), 2);
    assert_eq!(read(&by("Fire rating")), ["R 90", "R 30"]);
    for fact in ["material", "Fire rating"] {
        let colours: Vec<_> = tones(&book, "columns", &by(fact)).iter().map(|t| t.colour).collect();
        assert!(colours[2] != colours[0], "{fact}");
        assert!(colours.iter().enumerate().all(|(i, c)| i == 2 || *c == colours[0]), "{fact}");
    }
    // What says nothing of it is as on paper.
    assert_eq!(tones(&book, "door", &by("material")), tones(&book, "door", &Dress::default()));
    let names: Vec<String> = labels(&book).into_iter().map(|(_, name)| name).collect();
    assert_eq!(names[..4], ["Kind", "Material", "Layer", "Level"]);
    assert!(
        names.len() == 6 && ["Bolted", "Fire rating"].iter().all(|p| names[4..].iter().any(|n| n == p)),
        "{names:?}"
    );
}

/// By material a part is as its material looks, the same as on paper, and not as a code has it.
#[test]
fn by_material_elements_have_the_colours_of_their_materials() {
    let book = columns();
    let paper = tones(&book, "columns", &Dress::default());
    let of: Vec<Colour> = tones(&book, "columns", &by("material")).iter().map(|t| t.colour).collect();
    assert_eq!(of, paper.iter().map(|t| t.colour).collect::<Vec<_>>());
    assert!(of[2] != of[0]);
    assert!(by("material").key(&book).iter().all(|(_, colour)| of.contains(colour)), "the key has the same");
    // A rating has no colour of its own.
    let rated = tones(&book, "columns", &by("Fire rating"));
    assert!(rated.iter().zip(&of).all(|(t, own)| t.colour != *own));
}

/// White shows no colour that a part is given, and paper does; where the part moves, both show it.
#[test]
fn a_look_that_shows_nothing_of_a_new_colour_hides_it() {
    let was = columns();
    let white = Dress { style: Style::White, ..Dress::default() };
    let with = |edit: Edit| {
        let mut now = was.clone();
        commit(&mut now, &mut History::default(), vec![edit], st(50)).unwrap();
        now
    };
    let mut def = was.part(&pid("door")).unwrap().def.clone();
    def.about.colour = Some(Colour(0x00cc_2200));
    let red = with(Edit::SetPart { id: pid("door"), def });
    assert!(white.hides(&was, &red));
    assert!(!Dress::default().hides(&was, &red) && !white.hides(&was, &was));
    assert!(!white.hides(&was, &with(Edit::DeletePart { id: pid("door") })), "every look shows that it goes");
}

#[test]
fn what_is_of_glass_is_seen_through_in_every_style() {
    let mut book = columns();
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    def.places.about(PlaceId(1)).unwrap().material = Some(Material::Glass.into());
    commit(&mut book, &mut History::default(), vec![Edit::SetPart { id: pid("columns"), def }], st(3)).unwrap();
    for style in [Style::Model, Style::White, Style::Xray, Style::Element] {
        let tones = tones(&book, "columns", &Dress { style, by: Fact::Material, ..Dress::default() });
        assert!(tones[1].cover < 0.5 && !tones[1].hides, "{style:?}");
        let through = style == Style::Xray;
        assert!(tones.iter().enumerate().all(|(i, t)| i == 1 || (t.hides && (t.cover < 1.0) == through)), "{style:?}");
    }
    assert!(by("material").key(&book).iter().all(|(said, _)| said.shown() != Material::Glass.name()));
    // Of a model in plaster the glass is clear, and not blue (4.13).
    let white = tones(&book, "columns", &Dress { style: Style::White, ..Dress::default() });
    assert!(white.iter().all(|t| t.colour == Colour(0xff_ffff)), "{white:?}");
}

/// On paper the outline is wider than the edges within; a model in plaster has thin edges alone.
#[test]
fn a_look_says_how_wide_its_outline_is() {
    let outline = |style| Dress { style, ..Dress::default() }.drawn().outline;
    let all = [Style::Model, Style::Element, Style::White, Style::Xray];
    assert_eq!(all.map(outline), [2.0, 2.0, 0.0, 0.0]);
}

/// A look has widths of its own until one says others (4.13, V586). With 0 and 0 there are no lines at all, but where nothing else shows a solid.
#[test]
fn lines_are_as_wide_as_a_look_says() {
    let wide = |style, lines| {
        let drawn = Dress { style, lines, ..Dress::default() }.drawn();
        [drawn.outline, drawn.line]
    };
    assert_eq!(wide(Style::White, None), [0.0, THIN]);
    assert_eq!(wide(Style::White, Some([3.0, 1.0])), [3.0, 1.0]);
    assert_eq!(wide(Style::Model, Some([0.0, 0.0])), [0.0, 0.0]);
    assert_eq!(wide(Style::Xray, Some([0.0, 0.0])), [0.0, THIN]);
    let (dress, text) =
        (Dress { lines: Some([3.5, 0.0]), ..Dress::default() }, r#"{"style":"model","lines":[3.5,0.0]}"#);
    assert_eq!(json::to_string(&dress), text);
    assert_eq!(json::from_str::<Dress>(text).unwrap(), dress);
    for wrong in ["[-1,0]", "[0,8.5]", "[2]"] {
        assert!(json::from_str::<Dress>(&format!(r#"{{"style":"model","lines":{wrong}}}"#)).is_err(), "{wrong}");
    }
}

/// The less there is of the faces, the more the edges behind come forward; with none it is the full wireframe, in which every line is as strong as any other but
/// for how far off it is, and no face stops a click (V620).
#[test]
fn an_xray_with_no_faces_is_the_full_wireframe() {
    let drawn = |faces| Dress { style: Style::Xray, xray: [faces, 0.0, 50.0], ..Dress::default() }.drawn();
    assert_eq!((drawn(5.0).line, drawn(5.0).behind, drawn(5.0).fades), (THIN, 0.18, 0.5));
    assert_eq!((drawn(0.0).line, drawn(0.0).behind), (1.5, 1.0));
    assert!(drawn(2.0).behind > drawn(3.0).behind && drawn(2.0).line > drawn(3.0).line);
    assert_eq!(drawn(40.0).behind, 0.18);
    let bare = |style, faces| Dress { style, xray: [faces, 0.0, 50.0], ..Dress::default() }.bare();
    assert_eq!([bare(Style::Xray, 0.0), bare(Style::Xray, 1.0), bare(Style::Model, 0.0)], [true, false, false]);
    assert_eq!(Dress::default().drawn().fades, 0.0);

    let book = columns();
    let tone = |xray| tones(&book, "columns", &Dress { style: Style::Xray, xray, ..Dress::default() })[0];
    assert_eq!([tone([0.0, 0.0, 0.0]).cover, tone([30.0, 0.0, 0.0]).cover], [0.0, 0.3]);
    assert!(tone([30.0, 50.0, 0.0]).colour != tone([30.0, 0.0, 0.0]).colour);
    assert_eq!(tone([30.0, 100.0, 0.0]).colour, Colour(0xff_ffff));
}

/// A file or a call of before says `paper`, `see-through` or `lines`.
#[test]
fn a_look_of_before_is_read_as_what_it_is_now() {
    let read = |text: &str| json::from_str::<Dress>(text).unwrap();
    assert_eq!(read(r#"{"style":"paper"}"#), Dress::default());
    assert_eq!(read(r#"{"style":"see-through"}"#), Dress { style: Style::Xray, ..Dress::default() });
    let lines = read(r#"{"style":"lines","lines":[0,1]}"#);
    assert!(lines.bare() && lines.lines == Some([0.0, 1.0]));
    assert_eq!(json::to_string(&lines), r#"{"style":"x-ray","lines":[0.0,1.0],"xray":[0.0,0.0,50.0]}"#);
    assert_eq!(read(&json::to_string(&lines)), lines);
    for wrong in ["[-1,0,0]", "[0,101,0]", "[5,0]"] {
        assert!(json::from_str::<Dress>(&format!(r#"{{"style":"x-ray","xray":{wrong}}}"#)).is_err(), "{wrong}");
    }
}

/// By the layer of the one place, the others stay seen.
#[test]
fn what_lies_on_a_hidden_layer_is_seen_in_no_style() {
    let mut book = columns();
    let (id, name) = (LayerId("away".into()), "Away".to_owned());
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    def.places.about(PlaceId(1)).unwrap().layer = Some(id.clone());
    let hidden = LayerDef { hidden: true, ..LayerDef::new(name) };
    let edits = vec![Edit::AddLayer { id, def: hidden }, Edit::SetPart { id: pid("columns"), def }];
    commit(&mut book, &mut History::default(), edits, st(3)).unwrap();
    for style in [Style::Model, Style::White, Style::Xray, Style::Element] {
        let tones = tones(&book, "columns", &Dress { style, by: Fact::Material, ..Dress::default() });
        assert!(tones.iter().enumerate().all(|(i, t)| (t.cover < 0.0) == (i == 1)), "{style:?}");
        assert!(!tones[1].hides, "{style:?}");
    }
}

#[test]
fn what_lies_on_a_faded_layer_is_seen_thin_and_hides_no_line_behind_it() {
    let mut book = columns();
    let (id, name) = (LayerId("guide".into()), "Guide".to_owned());
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    def.places.about(PlaceId(1)).unwrap().layer = Some(id.clone());
    let faded = LayerDef { faded: true, ..LayerDef::new(name) };
    let edits = vec![Edit::AddLayer { id, def: faded }, Edit::SetPart { id: pid("columns"), def }];
    commit(&mut book, &mut History::default(), edits, st(3)).unwrap();
    let tones = tones(&book, "columns", &Dress { style: Style::Model, by: Fact::Material, ..Dress::default() });
    assert!(
        tones.iter().enumerate().all(|(i, t)| (t.cover, t.hides) == if i == 1 { (0.3, false) } else { (1.0, true) })
    );
}

#[test]
fn a_dress_is_kept_in_few_words() {
    for (dress, text) in [
        (Dress::default(), r#"{"style":"model"}"#),
        (by("material"), r#"{"style":"element","by":"material"}"#),
        (by("Fire rating"), r#"{"style":"element","by":"Fire rating"}"#),
        (Dress { figures: true, ..Dress::default() }, r#"{"style":"model","figures":true}"#),
        (lit(Kind::Drawing, [200.0, 45.0]), r#"{"style":"model","light":"drawing"}"#),
        (lit(Kind::Sun, [200.0, 45.0]), r#"{"style":"model","light":"sun","sun":[200.0,45.0]}"#),
        (lit(Kind::Soft, [90.0, 30.0]), r#"{"style":"model","sun":[90.0,30.0]}"#),
    ] {
        assert_eq!(json::to_string(&dress), text);
        assert_eq!(json::from_str::<Dress>(text).unwrap(), dress);
    }
    assert!(json::from_str::<Dress>(r#"{"style":"velvet"}"#).is_err());
    for low in ["[200,0]", "[200,91]", "[200]"] {
        assert!(
            json::from_str::<Dress>(&format!(r#"{{"style":"model","light":"sun","sun":{low}}}"#)).is_err(),
            "{low}"
        );
    }
}

/// How strong the shadows are and how warm is kept beside any light; an older file has neither, and looks as it did (2.54).
#[test]
fn shadows_are_as_strong_and_as_warm_as_a_look_says() {
    let usual: Dress = json::from_str(r#"{"style":"model","light":"sun","sun":[90,30]}"#).unwrap();
    assert_eq!(usual.light.shadows, [100.0, 0.0]);
    for (shadows, text) in [
        ([0.0, 0.0], r#"{"style":"model","shadows":[0.0,0.0]}"#),
        ([200.0, -100.0], r#"{"style":"model","shadows":[200.0,-100.0]}"#),
        ([100.0, 35.0], r#"{"style":"model","shadows":[100.0,35.0]}"#),
    ] {
        let dress = Dress { light: Shine { shadows, ..Shine::default() }, ..Dress::default() };
        assert_eq!(json::to_string(&dress), text);
        assert_eq!(json::from_str::<Dress>(text).unwrap(), dress);
    }
    for wrong in ["[-1,0]", "[201,0]", "[100,101]", "[100,-101]", "[100]"] {
        let text = format!(r#"{{"style":"model","shadows":{wrong}}}"#);
        assert!(json::from_str::<Dress>(&text).is_err(), "{wrong}");
    }
}

fn lit(kind: Kind, sun: [f64; 2]) -> Dress {
    Dress { light: Shine { kind, sun, ..Shine::default() }, ..Dress::default() }
}

/// What casts no shade shows no light, and keeps its own for when it is dressed otherwise.
#[test]
fn a_style_without_shades_has_soft_light() {
    for (style, kind) in [(Style::White, Kind::Sun), (Style::Xray, Kind::Soft)] {
        assert_eq!(Dress { style, ..lit(Kind::Sun, [90.0, 30.0]) }.shines().kind, kind, "{style:?}");
    }
}

/// "Front door black": on paper a part is of its own colour, and one place of another; a look that says something else by its colours,
/// or says nothing by them, keeps its own.
#[test]
fn a_part_is_seen_in_its_own_colour_on_paper() {
    let mut book = columns();
    let plain = [Style::White, Style::Xray].map(|style| Dress { style, ..Dress::default() });
    let before = plain.clone().map(|dress| tones(&book, "columns", &dress));
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    def.about.colour = Some(Colour(0x1e_1e1e));
    def.places.about(PlaceId(1)).unwrap().colour = Some(Colour(0xc0_2020));
    def.places.about(PlaceId(2)).unwrap().material = Some(Material::Glass.into());
    let glass = Dress { style: Style::White, ..Dress::default() };
    commit(&mut book, &mut History::default(), vec![Edit::SetPart { id: pid("columns"), def }], st(3)).unwrap();
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book, "it is kept");
    let seen = tones(&book, "columns", &Dress::default());
    let colours: Vec<u32> = seen.iter().map(|t| t.colour.0).collect();
    assert_eq!(colours[..3], [0x1e_1e1e, 0xc0_2020, 0x1e_1e1e]);
    assert!(seen[2].cover < 0.5 && !seen[2].hides, "a pane is tinted, and seen through all the same");
    for (dress, was) in plain.iter().zip(before) {
        assert_eq!(tones(&book, "columns", dress)[..2], was[..2], "{:?}", dress.style);
    }
    assert_eq!(
        tones(&book, "door", &Dress::default())[0].colour,
        tones(&columns(), "door", &Dress::default())[0].colour
    );
    assert!(tones(&book, "columns", &glass)[2].colour != Colour(0x1e_1e1e));
}

/// By layer an element has its layer's own colour, where the layer has one.
#[test]
fn by_layer_the_colours_are_those_of_the_layers() {
    let mut book = columns();
    let (red, none) = (LayerId("red".into()), LayerId("none".into()));
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    def.places.about(PlaceId(0)).unwrap().layer = Some(red.clone());
    def.places.about(PlaceId(1)).unwrap().layer = Some(none.clone());
    let own = LayerDef { colour: Some(Colour(0xc0_2020)), ..LayerDef::new("Red".into()) };
    let edits = vec![
        Edit::AddLayer { id: red, def: own },
        Edit::AddLayer { id: none, def: LayerDef::new("None".into()) },
        Edit::SetPart { id: pid("columns"), def },
    ];
    commit(&mut book, &mut History::default(), edits, st(3)).unwrap();
    let dress = by("layer");
    let seen = tones(&book, "columns", &dress);
    assert_eq!(seen[0].colour, Colour(0xc0_2020));
    assert!(seen[1].colour != seen[0].colour);
    let key = dress.key(&book);
    assert!(key.iter().any(|(_, colour)| *colour == Colour(0xc0_2020)), "and the legend says so");
}

/// A view can use the flags already resolved for each placement, in placement order.
#[test]
fn resolved_flags_give_the_same_tones_as_the_layer_records() {
    let mut book = columns();
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    let mut edits = Vec::new();
    for (place, name, hidden, faded) in [(0, "Away", true, false), (1, "Guide", false, true)] {
        let id = LayerId(name.into());
        def.places.about(PlaceId(place)).unwrap().layer = Some(id.clone());
        let def = LayerDef { hidden, faded, ..LayerDef::new(name.into()) };
        edits.push(Edit::AddLayer { id, def });
    }
    edits.push(Edit::SetPart { id: pid("columns"), def });
    commit(&mut book, &mut History::default(), edits, st(3)).unwrap();
    let part = book.part(&pid("columns")).unwrap();
    for style in [Style::Model, Style::White, Style::Xray, Style::Element] {
        let dress = Dress { style, by: Fact::Material, ..Dress::default() };
        let key = dress.key(&book);
        let got = dress.tones_with(&book, part, &key, |_, place| (place.id == PlaceId(0), place.id == PlaceId(1)));
        assert_eq!(got, dress.tones(&book, part, &key), "{style:?}");
    }
}
