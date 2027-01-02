//! A section prints as a technical or as a concept drawing (4.14): the widths on the page are those of the manner, whatever the scale, what
//! is cut is hatched or solid, and the drawing itself stays as it is.

use crate::hatched::of_a;
use crate::linked::{Rig, frame, iid, pid, sid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::manner::Manner;
use ludwig_book::model::{Anchor, Body, Definition, Edge, Pen, Rect, SheetKind, View};
use ludwig_book::page::{Ink, Page};
use ludwig_book::pen::Colour;
use ludwig_book::placed::Seen;
use ludwig_book::prints::{Base, But, Of, PrintDef, PrintId};
use ludwig_book::section::Shows;
use ludwig_book::{Point2, Point3, Vec3};
use ludwig_math::sorted::sort_by;

/// Upright through the openings of the frames: it cuts their posts, and the beam behind is seen.
const ACROSS: Frame =
    Frame::Plane { origin: Point3::new(0.0, 700.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };

fn look(manner: Option<Manner>) -> PrintDef {
    PrintDef { name: "Look".into(), base: Base::Black, manner, but: vec![] }
}

fn made_of(material: &str) -> Edit {
    Edit::SetPart { id: pid("frame"), def: Definition { about: of_a(material), ..frame() } }
}

/// The frames cut through, and a page with them at 1:`scale` in a look of this manner.
fn rig(material: &str, scale: f64, manner: Option<Manner>) -> Rig {
    let mut r = Rig::new();
    let shows = Shows { seen: Seen::Section, beyond: true, hidden: false };
    let print = PrintId("p".into());
    r.edit(vec![
        made_of(material),
        Edit::AddView { id: sid("a"), name: "a".into(), frame: ACROSS, shows },
        Edit::AddSheet { id: sid("page"), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::StyleSheet {
            sheet: sid("page"),
            paper: None,
            rect: Some(Rect { min: Point2::ORIGIN, max: Point2::new(420.0, 297.0) }),
            edge: Edge::Cut,
            veil: 0.5,
        },
        Edit::AddPrint { id: print.clone(), def: look(manner) },
        Edit::PrintIn { sheet: sid("page"), print: Some(print) },
    ]);
    assert!(r.recut());
    let body = Body::View(View::whole(sid("a"), scale));
    r.edit(vec![Edit::Add { sheet: sid("page"), id: iid("view"), pen: Pen::default(), layer: None, body }]);
    r
}

fn set(r: &mut Rig, def: PrintDef) {
    r.edit(vec![Edit::SetPrint { id: PrintId("p".into()), def }]);
}

/// What the page's files have, each once: the lines by their widths, hundredths of a mm, those of hatches, and the areas, each with its colour.
#[derive(Debug, Default, PartialEq)]
struct Told {
    lines: Vec<(u32, u32)>,
    hatches: Vec<(u32, u32)>,
    areas: Vec<u32>,
}

fn told(r: &Rig) -> Told {
    let (mut told, page) = (Told::default(), Page::of(&r.book, r.book.sheet(&sid("page")).unwrap()).unwrap());
    let wide = |mm: f64| (mm * 100.0).round() as u32;
    for mark in &page.marks {
        let colour = mark.colour.0 >> 8;
        match &mark.ink {
            Ink::Stroke { width, .. } => told.lines.push((wide(*width), colour)),
            Ink::Segments { width, .. } => told.hatches.push((wide(*width), colour)),
            Ink::Fill { .. } => told.areas.push(colour),
            _ => {}
        }
    }
    for list in [&mut told.lines, &mut told.hatches] {
        sort_by(list, |a, b| a.cmp(b));
        list.dedup();
    }
    told.areas.dedup();
    told
}

#[test]
fn a_technical_drawing_has_its_widths_at_any_scale_and_its_hatches_their_colour() {
    for scale in [50.0, 20.0, 5.0] {
        let r = rig("LW-RC", scale, Some(Manner::Technical));
        let want = Told { lines: vec![(18, 0), (50, 0)], hatches: vec![(13, 0x2e_7d4f)], areas: vec![] };
        assert_eq!(told(&r), want, "1:{scale}");
    }
    // Metal is solid and black, its edge fine.
    let want = Told { lines: vec![(18, 0), (25, 0)], hatches: vec![], areas: vec![0] };
    assert_eq!(told(&rig("LW-METAL", 5.0, Some(Manner::Technical))), want);
}

#[test]
fn a_concept_drawing_is_solid_where_it_is_cut_and_thin_elsewhere() {
    let concept = |material| told(&rig(material, 100.0, Some(Manner::Concept)));
    let solid = |colour| Told { lines: vec![(13, 0)], hatches: vec![], areas: vec![colour] };
    assert_eq!(concept("LW-RC"), solid(0));
    assert_eq!(concept("LW-MASONRY"), solid(0));
    assert_eq!(concept("LW-GROUND"), solid(0xe2_e2e0));
    assert_eq!(concept("LW-GLASS"), solid(0xff_ffff));
}

/// Only the page changes, it follows a material at once, and a line of the look beats the manner's colour.
#[test]
fn a_manner_is_the_pages_and_goes_with_the_materials() {
    let mut r = rig("LW-RC", 50.0, None);
    let (plain, drawing) = (told(&r), r.book.sheet(&sid("a")).unwrap().clone());
    assert!(plain.areas.is_empty() && plain.lines.contains(&(50, 0)) && plain.lines.contains(&(25, 0)), "{plain:?}");
    set(&mut r, look(Some(Manner::Technical)));
    assert_ne!(told(&r), plain);
    assert_eq!(r.book.sheet(&sid("a")).unwrap(), &drawing, "the drawing is as it was");

    let mut cache = ludwig_book::cache::Cache::default();
    let mut screen = |r: &Rig| {
        let view = r.book.sheet(&sid("page")).unwrap().item(&iid("view")).unwrap();
        cache.get(&r.book, &sid("page"), view).parts.clone()
    };
    let before = screen(&r);
    r.edit(vec![made_of("LW-TIMBER")]);
    assert_ne!(screen(&r), before, "a line is as heavy as its solid's material says, before the view is cut anew too");
    assert!(r.recut());
    let want = Told { lines: vec![(18, 0), (35, 0)], hatches: vec![(13, 0xa5_672a)], areas: vec![] };
    assert_eq!(told(&r), want);

    let layer = ludwig_book::layer::LayerId("red".into());
    let def = ludwig_book::layer::LayerDef::new("Red".into());
    r.edit(vec![Edit::AddLayer { id: layer.clone(), def }]);
    let of_layer = But { of: Of::Layer(layer.clone()), colour: Some(Colour(0xc0_2020)) };
    set(&mut r, PrintDef { but: vec![of_layer], ..look(Some(Manner::Technical)) });
    let own = Default::default();
    let fill = iid("fill/frame/0/0");
    r.edit(vec![Edit::Lay { sheet: sid("a"), id: fill, layer: Some(layer), own }]);
    assert_eq!(told(&r).hatches, [(13, 0xa5_672a), (13, 0xc0_2020)]);

    set(&mut r, look(None));
    assert_eq!(told(&r).lines, plain.lines);
}
