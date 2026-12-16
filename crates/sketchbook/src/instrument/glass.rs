//! Two instruments made for the pleasure of the desk (D10, D11): round glasses with thick rims, whose lenses enlarge
//! the sketch below and whose rims hold a stroke, and a cocktail glass seen from above with an olive on a pick,
//! whose rim holds a stroke to a circle. Both keep one size, true on the paper like the template, so they lie
//! beside an A4 as they would on a desk.

use super::Kind;
use super::edge::Edge;
use super::form::{Form, Lens, Metal, STEEL, Sizing, bare, ring, v};
use crate::paint::Rgba;
use crate::{Dir2, Point2, Vec2};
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

/// Round glasses lying lenses up, as wide as a face: lenses 46 mm across in rims 5 mm thick, 12 mm apart, a keyhole
/// bridge between them and the hinges at the ends. The lenses enlarge by 1.6; each rim's outer edge holds a stroke
/// to its circle. The bridge turns them.
pub fn glasses() -> Form {
    const LENS: f64 = 23.0;
    const OUTER: f64 = 28.0;
    const GAP: f64 = 12.0;
    let x = OUTER + GAP / 2.0;
    let mut f = bare(Kind::Glasses, Sizing::Paper, (v(0.0, 12.0), 7.0), Point2::ORIGIN);
    // The bridge first, so the rims lie over its ends: an arched band 22.5° to 157.5° about a point below it.
    let hub = v(0.0, 5.0);
    let band: Vec<Point2> =
        arc(hub, 10.0, 6, 42).chain(arc(hub, 6.0, 6, 42).collect::<Vec<_>>().into_iter().rev()).collect();
    f.metal.push(Metal { rings: vec![band], colour: ACETATE });
    for side in [-1.0, 1.0] {
        let c = v(side * x, 0.0);
        // A hinge block at the outer end, shaded across its width, and its rivet on the rim.
        let (h0, h1) = (side * (x + OUTER - 3.0), side * (x + OUTER + 4.0));
        f.metal.push(Metal { rings: vec![vec![v(h0, 9.0), v(h1, 9.0), v(h1, 15.0), v(h0, 15.0)]], colour: ACETATE });
        f.metal.push(Metal { rings: vec![ring(c, OUTER), ring(c, LENS)], colour: ACETATE });
        let rivet = c + Vec2::new(side * 0.924, 0.383) * 25.5;
        f.metal.push(Metal { rings: vec![ring(rivet, 1.2)], colour: STEEL });
        f.lenses.push(Lens { c, r: LENS, power: 1.6, tint: Rgba(0xee_f4_fa_14) });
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
    f.lenses.push(Lens { c: Point2::ORIGIN, r: DRINK, power: 1.1, tint: Rgba(0xe6_df_b0_30) });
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
