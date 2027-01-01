//! Where two cubics meet, each given by its ends and the two control points between them.

use crate::vec::{Point2, Vec2};

/// A part of a curve this near to its chord, mm, is taken for it.
const FLAT: f64 = 1e-6;
/// Curves that run along each other come near in every part: so many pairs are looked at and no more.
const MOST: usize = 4096;
/// Two cubics that are not one curve meet in no more places than this. Two that stand for one curve, each by its own pieces, weave round
/// each other a millionth of a mm apart and cross in hundreds.
const PLACES: usize = 9;
/// Two places this near are one, mm: a crossing by the end of a part is found in both parts.
const ONE: f64 = 1e-4;

type Cubic = [Point2; 4];

/// Every place where two cubics cross, to a millionth of a mm; one where they only touch may be missed. Two that run along each
/// other have none that counts.
pub fn cubics_meet(one: &Cubic, other: &Cubic) -> Vec<Point2> {
    let [p, a, b, q] = *other;
    if *one == *other || *one == [q, b, a, p] {
        return vec![];
    }
    let (mut all, mut open) = (vec![], vec![(*one, *other)]);
    for _ in 0..MOST {
        let Some((c, d)) = open.pop() else { return if weave(&all) { vec![] } else { all } };
        if !close(&c, &d) {
            continue;
        }
        let bows = [bow(&c), bow(&d)];
        if bows.iter().all(|b| *b <= FLAT) {
            all.extend(chords(&c, &d));
        } else if bows[0] >= bows[1] {
            open.extend(halves(&c).map(|c| (c, d)));
        } else {
            open.extend(halves(&d).map(|d| (c, d)));
        }
    }
    vec![]
}

/// Whether these are more places than two cubics that are not one curve can meet in.
fn weave(all: &[Point2]) -> bool {
    let mut places: Vec<Point2> = vec![];
    for p in all {
        if places.iter().all(|q| q.distance(*p) > ONE) {
            places.push(*p);
        }
        if places.len() > PLACES {
            return true;
        }
    }
    false
}

/// Whether no line parts their control points: one along x or y, or along the chord of either. The chords' own tell two that
/// run side by side apart early, where boxes overlap all the way.
fn close(c: &Cubic, d: &Cubic) -> bool {
    let apart = |across: Vec2| {
        let reach = |c: &Cubic| {
            c.iter().map(|p| p.to_vec().dot(across)).fold([f64::MAX, f64::MIN], |[l, h], v| [l.min(v), h.max(v)])
        };
        let ([a, b], [e, f], hair) = (reach(c), reach(d), FLAT * across.length());
        a > f + hair || e > b + hair
    };
    let across = |[p, _, _, q]: &Cubic| (*q - *p).perp();
    ![Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), across(c), across(d)].into_iter().any(apart)
}

/// How far it bends away from an even walk along its chord, at the most.
fn bow([p, a, b, q]: &Cubic) -> f64 {
    a.distance(p.lerp(*q, 1.0 / 3.0)).max(b.distance(p.lerp(*q, 2.0 / 3.0)))
}

fn halves([p, a, b, q]: &Cubic) -> [Cubic; 2] {
    let (pa, ab, bq) = (p.lerp(*a, 0.5), a.lerp(*b, 0.5), b.lerp(*q, 0.5));
    let (l, r) = (pa.lerp(ab, 0.5), ab.lerp(bq, 0.5));
    let m = l.lerp(r, 0.5);
    [[*p, pa, l, m], [m, r, bq, *q]]
}

/// Where the chords cross, if they do within their ends or a hair beyond.
fn chords(c: &Cubic, d: &Cubic) -> Option<Point2> {
    let (u, v, w) = (c[3] - c[0], d[3] - d[0], d[0] - c[0]);
    let whole = u.cross(v);
    let [s, t] = [w.cross(v) / whole, w.cross(u) / whole];
    let within = |s: f64, long: f64| s * long >= -FLAT && (s - 1.0) * long <= FLAT;
    (within(s, u.length()) && within(t, v.length())).then(|| c[0].lerp(c[3], s))
}
