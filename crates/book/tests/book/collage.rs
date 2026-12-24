//! Pieces of paper (PLAN A2): what is kept is where the scissors went; the tear, the fibres and the shadow are derived.

use ludwig_book::collage::{Craft, Cutout, SHADOW, Texture, piece as laid, rings as rings_of};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::ground::on_dark;
use ludwig_book::hatch::{area, contains};
use ludwig_book::model::{Anchor, Body, Book, Fill, Hatch, ItemId, Pen, SheetId, SheetKind};
use ludwig_book::paint::{Geom, Part, hatch as paint};
use ludwig_book::{Point2, Vec2};

/// Sheet units per screen px that make one unit a paper mm.
const MM: f64 = 1.0 / ludwig_book::hatch::PX_PER_MM;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn piece(boundary: Vec<Point2>, texture: Texture, torn: Vec<[u32; 3]>) -> Hatch {
    let fill = Fill::Paper(Cutout { texture, torn });
    Hatch { fill, boundary, holes: Vec::new(), spans: Vec::new(), scale: MM }
}

fn square() -> Vec<Point2> {
    vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 60.0), p(0.0, 60.0)]
}

fn drawn(h: &Hatch) -> Vec<Part> {
    paint(h, Pen::default(), &|q| q, 1.0)
}

fn rings(part: &Part) -> &[Vec<Point2>] {
    let Geom::Rings(rings) = &part.geom else { panic!("{:?}", part.geom) };
    rings
}

#[test]
fn a_cut_piece_shows_its_exact_outline_over_a_shadow() {
    let parts = drawn(&piece(square(), Texture::Card, Vec::new()));
    assert_eq!(parts.len(), 3, "two rings of shadow and the paper");
    assert_eq!(parts[0].colour, SHADOW);
    assert_eq!(rings(&parts[2]), [square()], "to the bit");
    // On a dark sheet a dark paper stays as dark as it is.
    assert_eq!(on_dark(&parts), parts);
}

#[test]
fn a_torn_edge_strays_a_little_and_bares_its_fibres_inside() {
    let whole = drawn(&piece(square(), Texture::Card, vec![[0, 1, 2]]));
    let (face, band) = (&rings(&whole[2])[0], rings(&whole[3]));
    assert_eq!(band.len(), 2, "the edge and the face bound the fibres");
    assert!(band[0].len() > 80, "sampled along the tear: {}", band[0].len());
    for &q in &band[0] {
        let on_cut = q.y == 0.0 || q.y == 60.0 || q.x == 0.0;
        assert!(on_cut || ((q.x - 100.0).abs() < 1.2 && q.y > -1.2 && q.y < 61.2), "{q:?}");
    }
    assert!(square().iter().all(|c| band[0].contains(c)), "a tear ends at its corners");
    let mid = |ring: &[Point2]| {
        let on: Vec<f64> = ring.iter().filter(|q| q.x > 90.0 && q.y > 5.0 && q.y < 55.0).map(|q| q.x).collect();
        on.iter().sum::<f64>() / on.len() as f64
    };
    assert!(mid(face) < mid(&band[0]) - 0.3, "the colour begins further in: {} {}", mid(face), mid(&band[0]));
}

/// Two halves of one torn paper have one edge, whichever way each runs along it.
#[test]
fn the_two_halves_of_a_tear_fit() {
    let left = vec![p(0.0, 0.0), p(50.0, 0.0), p(44.0, 31.0), p(53.0, 60.0), p(0.0, 60.0)];
    let right = vec![p(50.0, 0.0), p(100.0, 0.0), p(100.0, 60.0), p(53.0, 60.0), p(44.0, 31.0)];
    let edge = |ring: Vec<Point2>, runs| {
        let parts = drawn(&piece(ring, Texture::Card, runs));
        rings(&parts[3])[0].iter().copied().filter(|q| q.x > 40.0 && q.x < 60.0).collect::<Vec<_>>()
    };
    let (a, mut b) = (edge(left, vec![[0, 1, 3]]), edge(right, vec![[0, 3, 5]]));
    // The right half's ring closes on the tear's first point.
    b.rotate_left(1);
    b.reverse();
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!(x.distance(*y) < 1e-9, "{x:?} {y:?}");
    }
}

#[test]
fn fibres_lie_on_the_paper_and_go_with_it() {
    let mut h = piece(square(), Texture::Kraft, Vec::new());
    h.holes.push(vec![p(20.0, 20.0), p(40.0, 20.0), p(40.0, 40.0), p(20.0, 40.0)]);
    let segs = |parts: &[Part]| -> Vec<[Point2; 2]> {
        let lines = |part: &Part| if let Geom::Lines { segs, .. } = &part.geom { segs.clone() } else { Vec::new() };
        parts.iter().flat_map(lines).collect()
    };
    let here = segs(&drawn(&h));
    assert!(here.len() > 400, "{}", here.len());
    assert!(here.iter().flatten().all(|&q| contains(&h, q)));
    let by = Vec2::new(7.0, -3.0);
    let moved = segs(&paint(&h, Pen::default(), &|q| q + by, 1.0));
    assert!(here.iter().zip(&moved).all(|(a, b)| a.map(|q| q + by) == *b), "moved, the same fibres");
    // A very large piece takes no more than its share.
    let far = |q: Point2| p(q.x * 200.0, q.y * 200.0);
    let large = piece(square().into_iter().map(far).collect(), Texture::News, Vec::new());
    assert!(segs(&drawn(&large)).len() < 4_000);
}

/// Whichever way its rings run, a piece has the same torn edges.
#[test]
fn a_ring_turned_round_keeps_its_tears() {
    let cut = Cutout { texture: Texture::Card, torn: vec![[0, 1, 2]] };
    let there = piece(square(), Texture::Card, cut.torn.clone());
    let mut round = square();
    round.reverse();
    // The edge from (100, 0) to (100, 60) is the reversed ring's second.
    let back = piece(round, Texture::Card, cut.torn.clone());
    let torn = |h: &Hatch| {
        let ring = rings_of(h, &cut).remove(0);
        let e = ring.iter().position(|c| c.1).unwrap();
        assert_eq!(ring.iter().filter(|c| c.1).count(), 1);
        [ring[e].0, ring[(e + 1) % 4].0]
    };
    assert_eq!(torn(&there), [p(100.0, 0.0), p(100.0, 60.0)]);
    assert_eq!(torn(&back), torn(&there));
    let again = laid(rings_of(&back, &cut), Texture::Card, MM);
    assert_eq!(rings_of(&again, &cut_of(&again)), rings_of(&back, &cut));
}

fn cut_of(h: &Hatch) -> Cutout {
    let Fill::Paper(cut) = &h.fill else { panic!() };
    cut.clone()
}

#[test]
fn a_piece_is_kept_read_and_refused_like_any_hatch() {
    let mut book = Book::new("p");
    let mut history = History::default();
    let sheet = SheetId("s".into());
    let add = |id: &str, body| Edit::Add {
        sheet: SheetId("s".into()),
        id: ItemId(id.into()),
        pen: Pen::default(),
        layer: None,
        body: Body::Hatch(body),
    };
    let mut nonce = 0;
    let mut run = |book: &mut Book, edits| {
        nonce += 1;
        commit(book, &mut history, edits, Stamp { nonce, at_ms: 1_797_000_000_000 })
    };
    let head = Edit::AddSheet { id: sheet.clone(), name: "S".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE };
    run(&mut book, vec![head]).unwrap();
    let kept = piece(square(), Texture::Kraft, vec![[0, 1, 3]]);
    run(&mut book, vec![add("a", kept.clone())]).unwrap();
    let back = Book::from_json(&book.to_json()).unwrap();
    assert_eq!(back, book);
    let Body::Hatch(h) = &back.sheet(&sheet).unwrap().items[0].body else { panic!() };
    assert_eq!((h, area(h)), (&kept, 6_000.0));
    // A cut gives it another outline, and a piece made of it lies right above it, under what was over it.
    run(&mut book, vec![add("over", piece(square(), Texture::Card, vec![]))]).unwrap();
    let small = piece(vec![p(0.0, 0.0), p(9.0, 0.0), p(9.0, 9.0)], Texture::Kraft, vec![]);
    let id = |id: &str| ItemId(id.into());
    let edits = vec![
        Edit::Recut { sheet: sheet.clone(), id: id("a"), hatch: small.clone() },
        add("off", small.clone()),
        Edit::Above { sheet: sheet.clone(), id: id("off"), of: id("a") },
    ];
    run(&mut book, edits).unwrap();
    let names = |b: &Book| b.sheet(&sheet).unwrap().items.iter().map(|i| i.meta.id.clone()).collect::<Vec<_>>();
    assert_eq!(names(&book), ["a", "off", "over"]);
    assert_eq!(book.sheet(&sheet).unwrap().items[0].body, Body::Hatch(small));
    for torn in [[0, 3, 5], [1, 0, 1], [0, 2, 2]] {
        assert!(run(&mut book, vec![add("b", piece(square(), Texture::Card, vec![torn]))]).is_err(), "{torn:?}");
    }
}

/// A damaged file's scale of -1 counted fibres for ever (found by a night of odd input); so did one too small to divide by,
/// and a piece so far out that one step along it is lost in rounding.
#[test]
fn a_piece_of_no_scale_or_far_out_is_drawn_in_the_end() {
    let far = square().into_iter().map(|q| q + Vec2::new(1e17, 1e17)).collect::<Vec<_>>();
    for (boundary, scale) in [(square(), -1.0), (square(), 5e-324), (square(), 0.0), (far, MM)] {
        for texture in [Texture::Kraft, Texture::News, Texture::Tissue] {
            drawn(&Hatch { scale, ..piece(boundary.clone(), texture, vec![]) });
        }
    }
}

#[test]
fn the_drawer_has_every_texture_and_no_colour_twice() {
    let looks = Craft::ALL.map(Craft::look);
    for t in [Texture::Card, Texture::Kraft, Texture::News, Texture::Tissue] {
        assert!(looks.iter().any(|l| l.1 == t), "{t:?}");
    }
    for (i, a) in looks.iter().enumerate() {
        assert!(looks[i + 1..].iter().all(|b| b.0 != a.0));
    }
}

#[test]
fn a_paper_given_to_another_piece_leaves_its_tears_behind() {
    let paper = |texture, torn: &[[u32; 3]]| Fill::Paper(Cutout { texture, torn: torn.to_vec() });
    let (kraft, news) = (paper(Texture::Kraft, &[[0, 1, 3]]), paper(Texture::News, &[[0, 0, 1]]));
    assert_eq!(kraft.onto(Some(&news)), paper(Texture::Kraft, &[[0, 0, 1]]));
    assert_eq!(kraft.onto(None), paper(Texture::Kraft, &[]));
}
