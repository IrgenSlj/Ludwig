//! Pins the exact bits of curve results that pass through transcendental functions. They must be the same on every
//! target (`docs/KERNEL.md` principle 7); a change here means curves moved on some platform.

use ludwig_math::angle::degree;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::guide::{Guide, meets};
use ludwig_plane::hit::{Hit, hits};
use ludwig_plane::offset::{self, Join};
use ludwig_plane::path::{Path, Span};

fn sample() -> Vec<f64> {
    let c = Point2::new(1234.5, -678.25);
    let (start, end) = (c + degree(17).vec() * 950.0, c + degree(253).vec() * 950.0);
    let arc = Arc::new(c, start, end, false, Tol::RESOLUTION).unwrap();
    let (q, d, b) = (arc.at(0.3), arc.tangent(0.7), arc.bbox());
    let circle = Circle::new(c, 950.0, Tol::RESOLUTION).unwrap();
    let r = circle.at(0.123);
    let far = Point2::new(3234.75, -1900.5);
    let (t, n) = arc.nearest(far).unwrap();
    let (u, _) = circle.nearest(far).unwrap();
    let (_, half) = arc.split(0.41, Tol::RESOLUTION).unwrap();
    let chord = Seg::new(Point2::new(1300.125, -700.5), Point2::new(2400.75, -2100.375), Tol::RESOLUTION).unwrap();
    let Hit::Cross { at, t1, t2 } = hits(&Curve::from(arc), &Curve::from(chord), Tol::RESOLUTION)[0] else {
        panic!("the chord crosses the arc")
    };
    let guide = Guide { through: chord.a(), deg: 120 };
    let [(tg, m)] = meets(&guide, &Curve::from(arc), Tol::RESOLUTION)[..] else {
        panic!("the guide meets the arc once")
    };
    let Ok(Curve::Arc(inner)) = offset::curve(&Curve::from(arc), -123.4, Tol::RESOLUTION) else {
        panic!("the arc has an inner offset")
    };
    // The arc and its chord as a loop: a round join at each corner outside, two crossings inside.
    let spans = [Span::Arc { center: c, to: end, ccw: false }, Span::Line { to: start }];
    let bow = Path::new(start, &spans, Tol::RESOLUTION).unwrap();
    let [outer, inner_bow] =
        [77.7, -77.7].map(|d| offset::closed(&bow, d, Join::Round, Tol::RESOLUTION).unwrap().remove(0));
    let round: f64 = outer.curves().iter().map(Curve::length).sum();
    let tip = inner_bow.start();
    vec![
        arc.sweep(),
        arc.length(),
        q.x,
        q.y,
        d.x(),
        d.y(),
        b.min.x,
        b.max.y,
        r.x,
        r.y,
        t,
        n.x,
        n.y,
        u,
        half.length(),
        at.x,
        t1,
        t2,
        m.x,
        m.y,
        tg,
        inner.start().x,
        inner.end().y,
        inner.length(),
        round,
        tip.x,
        tip.y,
    ]
}

#[test]
fn transcendental_results_are_pinned() {
    let got: Vec<u64> = sample().iter().map(|v| v.to_bits()).collect();
    if std::env::var_os("LUDWIG_PRINT_BITS").is_some() {
        println!("{got:#018x?}");
    }
    assert_eq!(got, PINNED.to_vec(), "values: {:?}", sample());
}

/// Recorded on aarch64-apple-darwin, Rust 1.95.0.
const PINNED: [u64; 27] = [
    0xc001504c6d400850, // sweep, clockwise 124°
    0x40a00ffee75ae7b5, // length
    0x40a09c23019aed4e, // point at 0.3, x
    0xc08f72442d0c78af, // point at 0.3, y
    0xbfee08228508d8e6, // tangent at 0.7, x
    0xbfd6195d9e044000, // tangent at 0.7, y
    0x408de5f99c7d9896, // box min x (the end)
    0xc07907f338fb312b, // box max y (the start)
    0x409dea8f02bc29b2, // circle at 0.123 turns, x
    0xc02dfc5717734e40, // circle at 0.123 turns, y
    0x3fd8fe9b6fb8a8ac, // arc's nearest to a far point, t
    0x409ff48fa5ed56af, // arc's nearest, x
    0xc092565ccca3ffc1, // arc's nearest, y
    0x3fed34dcb272afc0, // circle's nearest, t
    0x4092f427aa995918, // second piece of a split at 0.41, length
    0x409cebca5c181e68, // a chord's crossing with the arc, x
    0x3fe12c0e67c57e20, // the crossing on the arc, t
    0x3fe003cbfc91f11e, // the crossing on the chord, t
    0x409b5222ec9e9934, // a 120° guide's meeting with the arc, x
    0xc09714ab5ec7dfca, // the meeting, y
    0x3fe328c6e6551861, // the meeting on the arc, t
    0x409fa3ed114af09d, // the arc 123.4 mm to its inner side, start x
    0xc096f2ed114af09e, // its end y
    0x409bf3bcfcc77a35, // its length
    0x40b07dcd41b17781, // the length round the outer offset of the arc and its chord
    0x40a0642d9b4e9abf, // a corner of the inner one, x
    0xc0815a40f4d1179a, // that corner, y
];
