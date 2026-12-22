//! Two instruments made for the pleasure of the desk (D10, D11): round glasses with thick rims, whose lenses enlarge
//! the sketch below and whose rims hold a stroke, and a cocktail glass seen from above with an olive on a pick,
//! whose rim holds a stroke to a circle. Both keep one size, true on the paper like the template, so they lie
//! beside an A4 as they would on a desk.

use super::Kind;
use super::edge::Edge;
use super::form::{Form, Lens, Metal, STEEL, Sizing, bare, ring, v};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::paint::Rgba;
use ludwig_math::angle;

/// Black acetate, as the rims are made.
const ACETATE: Rgba = Rgba(0x24_20_1e_ff);
const OLIVE: Rgba = Rgba(0x71_80_30_ff);
const PIMENTO: Rgba = Rgba(0xb8_3a_2a_ff);

/// The points of a circle of radius `r` about `c` from `from` to `to` in steps of 3.75°, counter-clockwise.
fn arc(c: Point2, r: f64, from: usize, to: usize) -> impl Iterator<Item = Point2> {
    angle::circle(2).into_iter().skip(from).take(to + 1 - from).map(move |d| c + d * r)
}

/// An ellipse about `c`, half-axes `a` along `d` and `b` across it.
fn oval(c: Point2, d: Dir2, a: f64, b: f64) -> Vec<Point2> {
    angle::circle(2).into_iter().map(|u| c + d * (a * u.x()) + d.perp() * (b * u.y())).collect()
}

/// A band of half-width `h` along the straight run from `a` to `b`, rounded at both ends.
fn capsule(a: Point2, b: Point2, h: f64) -> Vec<Point2> {
    let d = Dir2::new(b - a).unwrap_or(Dir2::X);
    let turn = |p: Point2, u: Dir2| p + d * (h * u.x()) + d.perp() * (h * u.y());
    let dirs = angle::circle(2);
    let cap = |p: Point2, from: usize| (from..=from + 48).map(|i| turn(p, dirs[i % 96])).collect::<Vec<_>>();
    [cap(b, 72), cap(a, 24)].concat()
}

/// Round glasses lying lenses up, as wide as a face: lenses 46 mm across in rims 5 mm thick, 12 mm apart, an arched
/// bridge between them and rounded end pieces with a rivet each, all of the rims' acetate and thickness. The lenses
/// enlarge by 2, inside a thick glass edge 4 mm wide; each rim's outer edge holds a stroke to its circle. The bridge
/// turns them.
pub fn glasses() -> Form {
    const LENS: f64 = 23.0;
    const OUTER: f64 = 28.0;
    const GAP: f64 = 12.0;
    const BAND: f64 = OUTER - LENS;
    let x = OUTER + GAP / 2.0;
    let mut f = bare(Kind::Glasses, Sizing::Paper, (v(0.0, 13.0), 7.0), Point2::ORIGIN);
    // The bridge first, so the rims lie over its ends: an arched band from 45° to 135° about a point just below the
    // rims' centres, its ends cut square under the rims.
    let (hub, r) = (v(0.0, -1.0), 14.0);
    let outer = arc(hub, r + BAND / 2.0, 12, 36);
    let band: Vec<Point2> =
        outer.chain(arc(hub, r - BAND / 2.0, 12, 36).collect::<Vec<_>>().into_iter().rev()).collect();
    f.metal.push(Metal { rings: vec![band], colour: ACETATE });
    for side in [-1.0, 1.0] {
        let c = v(side * x, 0.0);
        // An end piece running out from under the rim, rounded at both ends, and its rivet near the tip.
        let (e0, e1) = (v(side * (x + OUTER - 4.0), 10.0), v(side * (x + OUTER + 4.0), 10.0));
        f.metal.push(Metal { rings: vec![capsule(e0, e1, BAND / 2.0)], colour: ACETATE });
        f.metal.push(Metal { rings: vec![ring(c, OUTER), ring(c, LENS)], colour: ACETATE });
        f.metal.push(Metal { rings: vec![ring(e1, 1.2)], colour: STEEL });
        f.lenses.push(Lens { c, r: LENS, power: 2.0, edge: 4.0, tint: Rgba(0xee_f4_fa_14), liquid: false });
        f.edges.push(Edge::Arc { c, r: OUTER, sector: None, inset: false });
    }
    f.edges.extend([-x, x].map(|x| Edge::Arc { c: v(x, 0.0), r: LENS, sector: None, inset: true }));
    f
}

/// A cocktail glass seen from above: a rim 110 mm across round the bowl, the drink filling it to 86 mm, and an olive
/// on a steel pick leaning across it. The drink enlarges a little and tints what lies below; the rim holds a stroke
/// to its circle. The olive turns it.
pub fn cocktail() -> Form {
    const RIM: f64 = 55.0;
    const DRINK: f64 = 43.0;
    let olive = v(10.0, -8.0);
    let d = Dir2::new(Vec2::new(-0.6, 0.8)).unwrap_or(Dir2::Y);
    let mut f = bare(Kind::Cocktail, Sizing::Paper, (olive, 10.0), Point2::ORIGIN);
    f.pieces.push(vec![ring(Point2::ORIGIN, RIM), ring(Point2::ORIGIN, DRINK)]);
    f.lenses.push(Lens { c: Point2::ORIGIN, r: DRINK, power: 1.1, edge: 0.0, tint: Rgba(0xe6_df_b0_30), liquid: true });
    // The pick through the olive, out over the rim to a ball; then the olive over it, long across the pick.
    let (a, b, n) = (olive - d * 14.0, olive + d * 75.0, d.perp() * 1.2);
    f.metal.push(Metal { rings: vec![vec![a - n, b - n, b + n, a + n]], colour: STEEL });
    f.metal.push(Metal { rings: vec![ring(b, 3.0)], colour: STEEL });
    f.metal.push(Metal { rings: vec![oval(olive, d.perp(), 12.0, 9.0)], colour: OLIVE });
    f.metal.push(Metal { rings: vec![oval(olive + d.perp() * 9.0, d.perp(), 2.6, 3.4)], colour: PIMENTO });
    f.edges.push(Edge::Arc { c: Point2::ORIGIN, r: RIM, sector: None, inset: false });
    f.edges.push(Edge::Arc { c: Point2::ORIGIN, r: DRINK, sector: None, inset: true });
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instrument::{Desk, Held, On, Scope};

    fn scope() -> Scope {
        Scope { units_per_px: 1.0, px_per_mm: 1.0, real_per_unit: None, paper_per_unit: 1.0, dark: false }
    }

    #[test]
    fn the_drink_is_a_liquid_whose_light_moves_and_the_glasses_lenses_are_still_glass() {
        use crate::instrument::look::{self, Look};
        let looks = |f: &Form| -> Vec<Look> {
            look::body(f, &crate::instrument::Reading::of(f, &scope())).iter().map(|c| c.look).collect()
        };
        let (drink, glasses) = (Form::of(Kind::Cocktail), Form::of(Kind::Glasses));
        assert!(drink.lenses.iter().all(|l| l.liquid) && glasses.lenses.iter().all(|l| !l.liquid));
        assert!(looks(&drink).contains(&Look::Liquid) && !looks(&drink).contains(&Look::Lens));
        assert!(looks(&glasses).contains(&Look::Lens) && !looks(&glasses).contains(&Look::Liquid));
    }

    #[test]
    fn the_glasses_are_held_by_frame_and_lens_turned_by_the_bridge_and_draw_round_their_rims() {
        let mut desk = Desk::default();
        desk.lay(Kind::Glasses, Point2::ORIGIN, (v(-500.0, -500.0), v(500.0, 500.0)), &scope());
        let f = Form::of(Kind::Glasses);
        let at = |p: Point2| desk.hit(p, &scope()).map(|(_, on)| on);
        // Laid centred, so its own mm are sheet units here.
        let (lo, hi) = f.bounds();
        let mid = v((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        let sheet = |p: Point2| p - mid.to_vec();
        assert_eq!(at(sheet(v(34.0, 0.0))), Some(On::Body), "the lens's middle");
        assert_eq!(at(sheet(v(34.0 + 25.0, -3.0))), Some(On::Body), "the rim");
        assert_eq!(at(sheet(v(0.0, 12.0))), Some(On::Grip), "the bridge");
        assert_eq!(at(sheet(v(0.0, -20.0))), None, "below the bridge, between the rims");
        let held = |p: Point2| desk.capture(sheet(p), 12.0, &scope());
        assert_eq!(held(v(34.0 + 30.0, -10.0)), Some(Held::Edge { kind: Kind::Glasses, edge: 1 }), "beside a rim");
        assert_eq!(held(v(34.0, 0.0)), None, "a lens takes the press");
        assert_eq!(f.lenses.len(), 2);
        assert!(f.lenses.iter().all(|l| l.power > 1.0));
        assert!(matches!(
            f.edges[..],
            [
                Edge::Arc { r: 28.0, sector: None, inset: false, .. },
                Edge::Arc { r: 28.0, sector: None, inset: false, .. },
                Edge::Arc { r: 23.0, sector: None, inset: true, .. },
                Edge::Arc { r: 23.0, sector: None, inset: true, .. }
            ]
        ));
    }

    #[test]
    fn the_glasses_and_the_drink_keep_their_size_on_the_paper_and_fit_beside_an_a4() {
        let far = Scope { units_per_px: 3.0, ..scope() };
        for (kind, lens) in [(Kind::Glasses, v(34.0, 0.0)), (Kind::Cocktail, v(-25.0, 15.0))] {
            let f = Form::of(kind);
            let (lo, hi) = f.bounds();
            assert!(hi.x - lo.x < 210.0 && hi.y - lo.y < 297.0, "{kind:?} lies within an A4");
            let mut desk = Desk::default();
            desk.lay(kind, Point2::ORIGIN, (v(-500.0, -500.0), v(500.0, 500.0)), &scope());
            let mid = v((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
            let (sheet, rim) = (lens - mid.to_vec(), Point2::new(lo.x - 1.0, 0.0) - mid.to_vec());
            for s in [scope(), far] {
                assert_eq!(desk.hit(sheet, &s).map(|(_, on)| on), Some(On::Body), "{kind:?}: the lens at any zoom");
                assert_eq!(desk.hit(rim, &s), None, "{kind:?}: just outside at any zoom");
            }
        }
    }

    #[test]
    fn the_glasses_small_parts_are_as_thick_as_the_rims_and_meet_them() {
        let f = Form::of(Kind::Glasses);
        let rims: Vec<Point2> = f.lenses.iter().map(|l| l.c).collect();
        let (lens, outer) = (f.lenses[0].r, 28.0);
        let near = |p: Point2| rims.iter().map(|c| p.distance(*c)).fold(f64::MAX, f64::min);
        let acetate: Vec<&Metal> = f.metal.iter().filter(|m| m.colour == ACETATE && m.rings.len() == 1).collect();
        assert_eq!(acetate.len(), 3, "the bridge and two end pieces");
        for m in &acetate {
            let pts = &m.rings[0];
            assert!(pts.iter().all(|p| near(*p) > lens), "no part lies over a lens");
            assert!(pts.iter().any(|p| near(*p) < outer - 1.0), "each part runs in under a rim");
        }
        // The bridge: an arched band, the rims' thickness at its crown, where the bridge turns them.
        let crown: Vec<f64> = acetate[0].rings[0].iter().filter(|p| p.x.abs() < 1e-6).map(|p| p.y).collect();
        assert_eq!(crown.len(), 2);
        assert!(((crown[0] - crown[1]).abs() - (outer - lens)).abs() < 1e-9, "the bridge is as thick as the rims");
        assert!(crown.iter().all(|y| (y - f.grip.0.y).abs() <= (outer - lens) / 2.0 + 1e-9), "the grip on the crown");
        // The end pieces: rounded at both ends, as thick as the rims, a steel rivet on each.
        for m in &acetate[1..] {
            let ys = m.rings[0].iter().map(|p| p.y);
            let (lo, hi) = ys.fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(y), b.max(y)));
            assert!((hi - lo - (outer - lens)).abs() < 1e-9, "an end piece is {} thick", hi - lo);
            assert!(m.rings[0].len() > 8, "rounded, not a block");
        }
        let mid = |r: &[Point2]| {
            Point2::ORIGIN + r.iter().map(|p| p.to_vec()).fold(Vec2::ZERO, |a, b| a + b) * (1.0 / r.len() as f64)
        };
        let rivets: Vec<Point2> = f.metal.iter().filter(|m| m.colour == STEEL).map(|m| mid(&m.rings[0])).collect();
        assert_eq!(rivets.len(), 2);
        for (r, m) in rivets.iter().zip(&acetate[1..]) {
            let xs = m.rings[0].iter().map(|p| p.x);
            let (lo, hi) = xs.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
            assert!(r.x > lo && r.x < hi && near(*r) > outer, "the rivet sits on its end piece, clear of the rim");
        }
        // The lenses: strong, with a thick glass edge; the drink has none.
        assert!(f.lenses.iter().all(|l| l.power >= 2.0 && l.edge > 0.0 && l.edge < l.r / 4.0));
        assert!(Form::of(Kind::Cocktail).lenses.iter().all(|l| l.edge == 0.0));
    }

    #[test]
    fn the_cocktail_glass_is_one_circle_with_the_olive_in_it() {
        let f = Form::of(Kind::Cocktail);
        let far = f.metal.iter().flat_map(|m| m.rings.iter().flatten()).map(|p| p.distance(Point2::ORIGIN));
        assert!(far.fold(0.0, f64::max) > 60.0, "the pick leans out over the rim");
        assert!(matches!(
            f.edges[..],
            [Edge::Arc { r: 55.0, inset: false, .. }, Edge::Arc { r: 43.0, inset: true, .. }]
        ));
        assert!(f.lenses[0].r < 55.0 && f.lenses[0].power > 1.0);
        let sized = crate::instrument::size::sized;
        assert!(!sized(Kind::Cocktail) && !sized(Kind::Glasses), "neither resizes");
    }
}
