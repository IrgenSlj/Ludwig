//! The faces where a section cuts the solids, in the model (V400), for 3D to lay on a view that the same plane cuts open: the lines and
//! hatches of the section's own drawing, and the ground they lie on in triangles.

use crate::Point2;
use crate::frame::Frame;
use crate::model::{Anchor, Body, Book, SheetId};
use crate::outline;
use crate::section;

/// What the section shows of its cut, little endian: how many corners its triangles have, a `u32`, x, y, z of each in `f32`, then its lines
/// and hatches as [`super::packed`] has them. `None` where that sheet cuts nothing.
pub fn section(book: &Book, id: &SheetId) -> Option<Vec<u8>> {
    let sheet = book.sheet(id).filter(|s| !s.head.meta.deleted && section::cuts(&s.head).is_some())?;
    let Anchor::View { frame, .. } = &sheet.head.anchor else { return None };
    // One loop in another of the same solid is a hole in it.
    let mut solids: Vec<(&str, Vec<Vec<Point2>>)> = Vec::new();
    for item in sheet.live() {
        let (Some(solid), Body::Path(line)) = (section::cut_solid(item), &item.body) else { continue };
        let ring = outline::points(&line.path);
        match solids.iter_mut().find(|(of, _)| *of == solid) {
            Some((_, rings)) => rings.push(ring),
            None => solids.push((solid, vec![ring])),
        }
    }
    let triangles: Vec<_> = solids.iter().flat_map(|(_, rings)| filled(rings)).collect();
    let corners = corners(frame, &triangles);
    let mut lines = Vec::new();
    super::on(book, frame, sheet.live().filter(|i| section::lies_on_cut(i)), &mut lines);
    let mut out = ((corners.len() / 3) as u32).to_le_bytes().to_vec();
    out.extend(corners.into_iter().flat_map(f32::to_le_bytes));
    out.extend(super::packed(&lines));
    Some(out)
}

fn corners(frame: &Frame, triangles: &[[Point2; 3]]) -> Vec<f32> {
    let mut out = Vec::with_capacity(triangles.len() * 9);
    for corners in triangles {
        if let [Some(a), Some(b), Some(c)] = corners.map(|p| frame.to_world(p)) {
            out.extend([a, b, c].iter().flat_map(|p| [p.x as f32, p.y as f32, p.z as f32]));
        }
    }
    out
}

/// What lies in an odd number of these rings, in triangles. Between two heights with no corner between them it is a row of pieces, each with
/// two sides; a piece goes on up while both its sides do.
fn filled(rings: &[Vec<Point2>]) -> Vec<[Point2; 3]> {
    let mut sides = Vec::new();
    for ring in rings {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if a.y != b.y {
                sides.push(if a.y < b.y { [*a, b] } else { [b, *a] });
            }
        }
    }
    let mut heights: Vec<f64> = sides.iter().flatten().map(|p| p.y).collect();
    ludwig_math::sorted::sort_by(&mut heights, f64::total_cmp);
    heights.dedup();
    let x = |side: usize, y: f64| {
        let [a, b] = sides[side];
        if y == b.y { b.x } else { a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)) }
    };
    let mut out = Vec::new();
    let mut close = |[left, right]: [usize; 2], from: f64, to: f64| {
        let [a, b, c, d] =
            [(left, from), (right, from), (right, to), (left, to)].map(|(side, y)| Point2::new(x(side, y), y));
        out.extend([[a, b, c], [a, c, d]]);
    };
    // The pieces that go on, and from where.
    let mut open: Vec<([usize; 2], f64)> = Vec::new();
    for pair in heights.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let over = (0..sides.len()).filter(|&i| sides[i][0].y <= from && sides[i][1].y >= to);
        let mut met: Vec<(f64, usize)> = over.map(|i| (x(i, (from + to) / 2.0), i)).collect();
        ludwig_math::sorted::sort_by(&mut met, |a, b| a.0.total_cmp(&b.0));
        let now: Vec<[usize; 2]> = met.chunks_exact(2).map(|two| [two[0].1, two[1].1]).collect();
        open.retain(|(sides, since)| {
            let on = now.contains(sides);
            if !on {
                close(*sides, *since, from);
            }
            on
        });
        for sides in now {
            if open.iter().all(|(known, _)| *known != sides) {
                open.push((sides, from));
            }
        }
    }
    if let Some(top) = heights.last() {
        open.into_iter().for_each(|(sides, since)| close(sides, since, *top));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(points: &[[f64; 2]]) -> Vec<Point2> {
        points.iter().map(|[x, y]| Point2::new(*x, *y)).collect()
    }

    fn area(of: &[[Point2; 3]]) -> f64 {
        of.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).abs() / 2.0).sum()
    }

    #[test]
    fn a_ring_is_filled_and_one_in_it_is_a_hole() {
        let square = ring(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        assert_eq!(filled(std::slice::from_ref(&square)).len(), 2, "no more triangles than it takes");
        let hole = ring(&[[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0]]);
        assert_eq!(area(&filled(&[square, hole])), 12.0);
        // An L with a slanted side.
        let bent = ring(&[[0.0, 0.0], [5.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]]);
        assert!((area(&filled(&[bent])) - 6.5).abs() < 1e-12);
        assert!(filled(&[]).is_empty());
    }
}
