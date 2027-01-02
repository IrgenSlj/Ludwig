//! Paper grain: the height of the paper's surface, anchored to the paper.
//!
//! The surface is three octaves of eased value noise over one lattice of random bytes. Each byte is the height at
//! one lattice point, and between points the height is the bilinear blend with smoothstep weights. The finer
//! octaves are scaled, turned by rational rotations (no trig) and shifted, so their lattices never line up. A
//! renderer samples the lattice as a texture: one fetch per octave, with the coordinate moved by the smoothstep of
//! its fraction so bilinear filtering gives the eased weights. The mip level comes from the unmoved footprint.
//!
//! The lattice comes with its mip levels, averaged here, and the variance of the eased field at each level
//! ([`Lattice::variance`]). Averaging removes height variance. A threshold on the averaged height would make
//! light lines vanish when zoomed out, so a renderer widens its threshold by the variance a level removed, and
//! the tone stays put at every zoom. A renderer uploads these levels as they are. A filter of its own would
//! not match the table.
//!
//! Everything here is integer hashing, integer sums and plain float arithmetic (no platform maths), so the bytes
//! and the table are the same on every target, wasm included.

use crate::Point2;
use crate::model::SheetHead;

/// Lattice cells per side. The field repeats after this many cells (614 mm at [`CELL_MM`]).
pub const SIDE: usize = 1024;
/// Mip levels, from `SIDE` down to one texel.
pub const LEVELS: usize = 11;
/// The base octave's lattice cell, in paper mm.
pub const CELL_MM: f64 = 0.6;

/// One octave of the field. A point `q` in base lattice cells is sampled at `turn(q) · scale + shift`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Octave {
    pub scale: f64,
    /// log2 of `scale`: how many mip levels above the base octave this one samples.
    pub lift: f64,
    pub weight: f64,
    /// A rotation as (cos, sin) of a rational right triangle.
    pub turn: (f64, f64),
    /// In this octave's lattice cells.
    pub shift: Point2,
}

/// The octaves. Scales 2.3 and 5.1 are not multiples of one another, and the turns come from the 3-4-5 and
/// 5-12-13 triangles. The weights sum to one.
pub const OCTAVES: [Octave; 3] = [
    Octave { scale: 1.0, lift: 0.0, weight: 0.5, turn: (1.0, 0.0), shift: Point2::new(0.0, 0.0) },
    Octave { scale: 2.3, lift: 1.201_634, weight: 0.3, turn: (0.6, 0.8), shift: Point2::new(17.3, 5.9) },
    Octave { scale: 5.1, lift: 2.350_497, weight: 0.2, turn: (5.0 / 13.0, 12.0 / 13.0), shift: Point2::new(3.1, 29.7) },
];

/// Where an octave samples the lattice for a point in base lattice cells.
pub fn octave_point(o: &Octave, q: Point2) -> Point2 {
    let (c, s) = o.turn;
    Point2::new((c * q.x - s * q.y) * o.scale + o.shift.x, (s * q.x + c * q.y) * o.scale + o.shift.y)
}

/// The lattice and its mip levels, one byte per texel, all levels in one buffer (level 0 first).
pub struct Lattice {
    bytes: Vec<u8>,
}

impl Default for Lattice {
    fn default() -> Self {
        Self::new()
    }
}

impl Lattice {
    /// The one lattice every paper shares; sheets differ by their offset ([`Field::offset`]).
    pub fn new() -> Lattice {
        let mut bytes = Vec::with_capacity(Self::range(LEVELS - 1).end);
        for j in 0..SIDE as u32 {
            for i in 0..SIDE as u32 {
                bytes.push((hash3(i, j, SALT)[0] >> 24) as u8);
            }
        }
        for l in 1..LEVELS {
            let (from, side) = (Self::range(l - 1), Self::side(l));
            for y in 0..side {
                for x in 0..side {
                    let at = |dx: usize, dy: usize| u32::from(bytes[from.start + (2 * y + dy) * 2 * side + 2 * x + dx]);
                    bytes.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        Lattice { bytes }
    }

    /// Texels per side at a level.
    pub const fn side(level: usize) -> usize {
        SIDE >> level
    }

    /// Where a level lies in [`Lattice::bytes`].
    pub fn range(level: usize) -> std::ops::Range<usize> {
        let start: usize = (0..level).map(|l| Self::side(l) * Self::side(l)).sum();
        start..start + Self::side(level) * Self::side(level)
    }

    /// Every level, level 0 first, each row by row.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn level(&self, level: usize) -> &[u8] {
        &self.bytes[Self::range(level)]
    }

    /// The height at a lattice point of a level, 0..=1, wrapping.
    fn texel(&self, level: usize, i: i64, j: i64) -> f64 {
        let s = Self::side(level) as i64;
        f64::from(self.bytes[Self::range(level).start + (j.rem_euclid(s) * s + i.rem_euclid(s)) as usize]) / 255.0
    }

    /// One octave's eased height at a point in its lattice cells, level 0: bilinear with smoothstep weights.
    pub fn eased(&self, p: Point2) -> f64 {
        let (i, j) = (p.x.floor(), p.y.floor());
        let (u, v) = (ease(p.x - i), ease(p.y - j));
        let (i, j) = (i as i64, j as i64);
        let top = lerp(self.texel(0, i, j), self.texel(0, i + 1, j), u);
        let bottom = lerp(self.texel(0, i, j + 1), self.texel(0, i + 1, j + 1), u);
        lerp(top, bottom, v)
    }

    /// The paper's height at a point in base lattice cells, 0..=1, at full detail.
    pub fn height(&self, q: Point2) -> f64 {
        OCTAVES.iter().map(|o| o.weight * self.eased(octave_point(o, q))).sum()
    }

    /// The same place as a stick of chalk feels it, 0 to 255: the finer octaves count for more, as a soft end follows the
    /// paper's slow waves, and the heights take the whole range.
    pub fn tooth(&self, q: Point2) -> u8 {
        let h: f64 = OCTAVES.iter().zip([0.22, 0.36, 0.42]).map(|(o, w)| w * self.eased(octave_point(o, q))).sum();
        ((h - 0.5) * 1.7 * 255.0 + 127.5).clamp(0.0, 255.0) as u8
    }

    /// The variance of one octave's eased field when sampled at each level, as a renderer samples it: the
    /// coordinate moved by the smoothstep of its base-cell fraction, then bilinear on that level's texels.
    /// Exact for this lattice: the mean of the squared field is a sum over neighbour products of the level's
    /// bytes (integer sums), each weighted by how the interpolation weights pair up on average.
    pub fn variance(&self) -> [f64; LEVELS] {
        let mut out = [0.0; LEVELS];
        for (l, v) in out.iter_mut().enumerate() {
            let side = Self::side(l);
            let bytes = self.level(l);
            let at = |x: usize, y: usize| u64::from(bytes[(y % side) * side + x % side]);
            // Sums of v(p) · v(p + lag) over the level, for the lags a bilinear blend pairs.
            let lags: [(usize, usize); 5] = [(0, 0), (1, 0), (0, 1), (1, 1), (side - 1, 1)];
            let mut sums = [0u64; 5];
            let mut total = 0u64;
            for y in 0..side {
                for x in 0..side {
                    let a = at(x, y);
                    total += a;
                    for (s, &(dx, dy)) in sums.iter_mut().zip(&lags) {
                        *s += a * at(x + dx, y + dy);
                    }
                }
            }
            let n = (side * side) as f64;
            let r = sums.map(|s| s as f64 / n / (255.0 * 255.0));
            let mean = total as f64 / n / 255.0;
            let (same, next) = pairing(l);
            // E[f²] = Σ K(dx) K(dy) R(dx, dy); K(0) = same, K(±1) = next; R is symmetric under negating the lag.
            let square = same * same * r[0] + 2.0 * same * next * (r[1] + r[2]) + 2.0 * next * next * (r[3] + r[4]);
            *v = (square - mean * mean).max(0.0);
        }
        out
    }
}

/// The salt of the lattice hash: a fixed choice, part of the format of the paper.
const SALT: u32 = 0x1a77;

/// An integer hash of three words to three: a linear step on each word, then two rounds in which each word
/// gains the product of the other two, with a shift between the rounds. Neighbouring inputs give unrelated
/// outputs.
pub(crate) fn hash3(x: u32, y: u32, z: u32) -> [u32; 3] {
    let mut v = [x, y, z].map(|a| a.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let mix = |v: &mut [u32; 3]| {
        v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
        v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
        v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    };
    mix(&mut v);
    v = v.map(|a| a ^ a >> 16);
    mix(&mut v);
    v
}

pub(crate) fn ease(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// How the two bilinear weights of one axis pair up on average at a level, as (E[w₀² + w₁²], E[w₀·w₁]). At
/// level 0 the weights are the smoothstep of a uniform fraction: (26/35, 9/70) exactly. Above it, one texel spans
/// 2^level base cells and the moved coordinate is not uniform in it, so the means come from quadrature over
/// each base cell. Gauss–Legendre with 4 nodes per piece is exact for these polynomials of degree 6; a piece
/// ends where the moved coordinate crosses a texel centre.
fn pairing(level: usize) -> (f64, f64) {
    const NODES: [(f64, f64); 4] = [
        (-0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
        (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
        (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
        (0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
    ];
    let span = (1u64 << level) as f64;
    let (mut same, mut next) = (0.0, 0.0);
    for k in 0..1u64 << level {
        // Base cell k of the texel: the moved coordinate, in texels, is (k + 0.5 + ease(f)) / span − 0.5.
        let at = |f: f64| (k as f64 + 0.5 + ease(f)) / span - 0.5;
        // The texel fraction t wraps where `at` crosses a whole number; find that f by bisection (ease rises).
        let mut cuts = vec![0.0];
        let (lo, hi) = (at(0.0), at(1.0));
        if hi.floor() > lo.floor() && hi.floor() != hi {
            let target = hi.floor();
            let (mut a, mut b) = (0.0, 1.0);
            for _ in 0..80 {
                let m = 0.5 * (a + b);
                if at(m) < target { a = m } else { b = m }
            }
            cuts.push(0.5 * (a + b));
        }
        cuts.push(1.0);
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let half = 0.5 * (b - a);
            for (x, wt) in NODES {
                let f = a + half * (x + 1.0);
                let u = at(f);
                let t = u - u.floor();
                same += wt * half * ((1.0 - t) * (1.0 - t) + t * t);
                next += wt * half * t * (1.0 - t);
            }
        }
    }
    (same / span, next / span)
}

/// The height variance the mips remove where the base octave's footprint is `2^base` lattice cells: each
/// octave's variance at level 0 less its variance at the level it samples, weighted by its weight squared.
/// Levels between two in the table blend linearly. A renderer adds this to the variance of its threshold's soft
/// edge, so a line keeps its tone when zoomed out.
pub fn removed(table: &[f64; LEVELS], base: f64) -> f64 {
    let at = |l: f64| {
        let l = l.clamp(0.0, (LEVELS - 1) as f64);
        let i = (l.floor() as usize).min(LEVELS - 2);
        lerp(table[i], table[i + 1], l - i as f64)
    };
    OCTAVES.iter().map(|o| o.weight * o.weight * (table[0] - at(base + o.lift))).sum()
}

/// Where a sheet's paper lies on the lattice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// Sheet units per base lattice cell.
    pub cell: f64,
    /// The sheet's place on the lattice, in base cells: two sheets of one stock do not share their grain.
    pub offset: [u32; 2],
}

impl Field {
    /// The point in base lattice cells under a sheet point.
    pub fn at(&self, p: Point2) -> Point2 {
        Point2::new(p.x / self.cell + f64::from(self.offset[0]), p.y / self.cell + f64::from(self.offset[1]))
    }
}

/// A sheet's grain where the sheet is paper (a page or a drawing sheet, in paper mm). `None` over a view or a
/// table, where a sheet unit is not a paper mm.
pub fn of(head: &SheetHead) -> Option<Field> {
    let mm = head.anchor.paper_per_unit().map(|k| 1.0 / k)?;
    let h = hash3(crate::ground::seed(&head.meta.id), 0, SALT);
    Some(Field { cell: CELL_MM * mm, offset: [h[0] % SIDE as u32, h[1] % SIDE as u32] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn lattice() -> &'static Lattice {
        static L: OnceLock<Lattice> = OnceLock::new();
        L.get_or_init(Lattice::new)
    }

    fn fnv(bytes: impl IntoIterator<Item = u8>) -> u64 {
        bytes.into_iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    }

    #[test]
    fn the_lattice_and_its_levels_are_pinned() {
        let l = lattice();
        assert_eq!(l.bytes().len(), (4 * SIDE * SIDE - 1) / 3);
        assert_eq!(Lattice::range(LEVELS - 1).len(), 1);
        assert_eq!(fnv(l.bytes().iter().copied()), LATTICE_BITS);
    }

    #[test]
    fn a_stick_feels_peaks_and_hollows_over_the_whole_range() {
        let of = |i: i32| lattice().tooth(Point2::new(f64::from(i % 100) * 0.21, f64::from(i / 100) * 0.21));
        let mut count = [0; 4];
        (0..10_000).for_each(|i| count[usize::from(of(i) / 64)] += 1);
        assert!(count.iter().all(|n| *n > 400) && count[1] + count[2] > 5_000, "{count:?}");
    }

    #[test]
    fn each_level_is_the_rounded_mean_of_four_texels() {
        let l = lattice();
        for level in [1, 5, LEVELS - 1] {
            let (up, side) = (l.level(level - 1), Lattice::side(level));
            for (x, y) in [(0, 0), (side - 1, 0), (side / 2, side - 1)] {
                let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(dx, dy)| u32::from(up[(2 * y + dy) * 2 * side + 2 * x + dx]))
                    .sum();
                assert_eq!(u32::from(l.level(level)[y * side + x]), (s + 2) / 4);
            }
        }
    }

    #[test]
    fn the_bytes_are_spread_evenly() {
        let mut count = [0u32; 256];
        lattice().level(0).iter().for_each(|&b| count[b as usize] += 1);
        let expect = (SIDE * SIDE / 256) as f64;
        // Chi-square with 255 degrees of freedom stays far below 400 for an even spread.
        let chi: f64 = count.iter().map(|&c| (f64::from(c) - expect).powi(2) / expect).sum();
        assert!(chi < 400.0, "chi-square {chi}");
    }

    #[test]
    fn level_zero_pairs_as_the_exact_integrals() {
        let (same, next) = pairing(0);
        assert!((same - 26.0 / 35.0).abs() < 1e-14, "{same}");
        assert!((next - 9.0 / 70.0).abs() < 1e-14, "{next}");
        // Each pair of weights sums to one, at every level.
        for l in 0..LEVELS {
            let (s, n) = pairing(l);
            assert!((s + 2.0 * n - 1.0).abs() < 1e-12, "level {l}");
        }
    }

    /// The field's variance by brute force: a renderer's sample of one octave at a level, at points spread
    /// uniformly over the whole lattice by the hash.
    fn sampled(l: &Lattice, level: usize) -> f64 {
        let span = (1u64 << level) as f64;
        let n = 1u32 << 18;
        let (mut m, mut m2) = (0.0, 0.0);
        for k in 0..n {
            let h = hash3(k, level as u32, 0x5eed);
            let c = |w: u32| f64::from(w) / 4_294_967_296.0 * SIDE as f64;
            let moved = |c: f64| (c.floor() + 0.5 + ease(c - c.floor())) / span - 0.5;
            let (x, y) = (moved(c(h[0])), moved(c(h[1])));
            let (i, j) = (x.floor(), y.floor());
            let (u, v) = (x - i, y - j);
            let (i, j) = (i as i64, j as i64);
            let top = lerp(l.texel(level, i, j), l.texel(level, i + 1, j), u);
            let bottom = lerp(l.texel(level, i, j + 1), l.texel(level, i + 1, j + 1), u);
            let h = lerp(top, bottom, v);
            m += h;
            m2 += h * h;
        }
        let n = f64::from(n);
        m2 / n - (m / n) * (m / n)
    }

    #[test]
    fn the_variance_table_matches_the_field_sampled() {
        let l = lattice();
        let table = l.variance();
        // A uniform byte has variance (256² − 1) / 12 / 255² ≈ 0.0840; eased at level 0 it keeps (26/35)² of it.
        assert!((table[0] - 0.0840 * (26.0_f64 / 35.0).powi(2)).abs() < 0.0005, "{}", table[0]);
        for level in [0, 1, 3] {
            let s = sampled(l, level);
            assert!(
                (s - table[level]).abs() < 0.02 * table[level],
                "level {level}: table {} sampled {s}",
                table[level]
            );
        }
        // Each level averages four independent texels, so the variance falls about fourfold, down to the floor
        // the byte rounding leaves (1/12 of a step, 1.3e-6).
        for w in table[1..7].windows(2) {
            assert!(w[1] < w[0] / 3.0 && w[1] > w[0] / 5.0, "{table:?}");
        }
        assert_eq!(fnv(table.iter().flat_map(|v| v.to_bits().to_le_bytes())), VARIANCE_BITS);
    }

    #[test]
    fn the_octaves_are_the_decided_ones() {
        assert!((OCTAVES.iter().map(|o| o.weight).sum::<f64>() - 1.0).abs() < 1e-12);
        for o in OCTAVES {
            let (c, s) = o.turn;
            assert!((c * c + s * s - 1.0).abs() < 1e-12, "a turn keeps lengths");
            assert!((o.lift.exp2() - o.scale).abs() < 1e-5, "{o:?}");
        }
    }

    #[test]
    fn zooming_out_removes_variance_up_to_all_of_it() {
        let table = lattice().variance();
        assert_eq!(removed(&table, -4.0), 0.0, "every octave sharp");
        let mut last = 0.0;
        for k in -30..=120 {
            let r = removed(&table, f64::from(k) / 10.0);
            assert!(r >= last, "never less removed further out");
            last = r;
        }
        let all: f64 = OCTAVES.iter().map(|o| o.weight * o.weight * table[0]).sum();
        assert_eq!(removed(&table, 12.0), all);
    }

    #[test]
    fn the_height_is_pinned_and_in_range() {
        let l = lattice();
        let samples: Vec<f64> =
            (0..4096).map(|k| l.height(Point2::new(k as f64 * 0.731 - 900.0, k as f64 * 1.379 + 37.0))).collect();
        assert!(samples.iter().all(|h| (0.0..=1.0).contains(h)));
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((mean - 0.5).abs() < 0.02, "{mean}");
        assert_eq!(fnv(samples.iter().flat_map(|v| v.to_bits().to_le_bytes())), HEIGHT_BITS);
    }

    #[test]
    fn the_field_repeats_only_after_the_whole_lattice() {
        let l = lattice();
        let at = |x: f64| l.eased(Point2::new(x, 3.25));
        assert_eq!(at(10.5).to_bits(), at(10.5 + SIDE as f64).to_bits());
        assert_ne!(at(10.5).to_bits(), at(10.5 + (SIDE / 2) as f64).to_bits());
    }

    #[test]
    fn a_sheet_finds_its_grain_by_its_id() {
        use crate::model::{Anchor, Edge, Meta, SheetKind};
        use crate::order::OrderKey;
        let meta = Meta { id: "s1".into(), version: 1, nonce: 1, deleted: false, order: OrderKey::first(), at_ms: 0 };
        let mut head = SheetHead {
            meta,
            name: "S".into(),
            kind: SheetKind::Paper,
            anchor: Anchor::PAGE,
            paper: None,
            veil: 0.4,
            edge: Edge::Cut,
            rect: None,
            home: None,
            hidden: false,
            without: Vec::new(),
            was: Vec::new(),
            solids: Vec::new(),
            apart: false,
            folder: None,
            locked: false,
            opacity: 1.0,
            title: None,
            print: None,
            legend: false,
            lists: Vec::new(),
            hung: Vec::new(),
            below: 1.0,
            sun: crate::model::USUAL_SUN,
            family: None,
            shows: None,
            stands: None,
        };
        let a = of(&head).expect("a page is paper");
        assert_eq!(a.cell, CELL_MM);
        assert_eq!(of(&head), Some(a));
        head.meta.id = "s2".into();
        assert_ne!(of(&head).map(|f| f.offset), Some(a.offset));
        assert_eq!(
            a.at(Point2::new(0.6, 1.2)),
            Point2::new(1.0 + f64::from(a.offset[0]), 2.0 + f64::from(a.offset[1]))
        );
        head.anchor = Anchor::View { view: "plan".into(), frame: crate::frame::Frame::plan(crate::Point3::ORIGIN) };
        assert_eq!(of(&head), None, "over a view a sheet unit is not a paper mm");
    }

    const LATTICE_BITS: u64 = 7_166_093_760_416_779_097;
    const VARIANCE_BITS: u64 = 16_045_821_544_834_347_658;
    const HEIGHT_BITS: u64 = 18_382_674_194_672_250_056;
}
