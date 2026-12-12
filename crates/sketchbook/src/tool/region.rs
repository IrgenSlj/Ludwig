//! Closed regions on a sheet: what a tap with the fill tool fills.
//!
//! A region is bounded by an item that closes on itself: a closed line, a fill's outer ring, or a stroke whose ends
//! meet. A tap picks the smallest such ring around it; closed rings inside that one, and not around the tap, become
//! its holes. Rings come from the derived cache, so they are placed and traced once per item state.

use super::Cx;
use crate::V2;
use crate::cache::Cache;
use crate::hit::{Bounds, Shape, winding};
use crate::model::{Sheet, SheetId};

/// How near a stroke's ends must be, in screen px, for it to close a region.
const CLOSE_PX: f64 = 12.0;

/// A closed region: an outer ring and the rings cut out of it, in sheet units.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub boundary: Vec<V2>,
    pub holes: Vec<Vec<V2>>,
}

/// Twice the signed area of a ring.
fn area2(ring: &[V2]) -> f64 {
    (0..ring.len()).map(|i| ring[i].cross(ring[(i + 1) % ring.len()])).sum()
}

/// The ring a derived shape closes, if it does.
fn ring(shape: &Shape, tol: f64) -> Option<Vec<V2>> {
    let mut ring: Vec<V2> = match shape {
        Shape::Line(nodes) => {
            let (first, last) = (nodes.first()?.at, nodes.last()?.at);
            if first.dist(last) > tol {
                return None;
            }
            nodes.iter().map(|n| n.at).collect()
        }
        Shape::Area(rings) => rings.first()?.clone(),
        Shape::Quad(_) => return None,
    };
    if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
        ring.pop();
    }
    (ring.len() >= 3 && area2(&ring).abs() > 0.0).then_some(ring)
}

fn inside(ring: &[V2], p: V2) -> bool {
    winding(p, ring) != 0
}

/// Every closed ring on the sheet with its box.
fn rings(sheet: &Sheet, id: &SheetId, cache: &mut Cache, tol: f64) -> Vec<(Bounds, Vec<V2>)> {
    sheet
        .live()
        .filter_map(|item| {
            let d = cache.get(id, item);
            let r = ring(&d.shape, tol)?;
            Some((Bounds::of(r.iter().copied())?, r))
        })
        .collect()
}

impl Region {
    /// The region a tap at `p` fills, if any.
    pub fn at(cx: &mut Cx, p: V2) -> Option<Region> {
        let sheet = cx.book.sheet(cx.sheet)?;
        let all = rings(sheet, cx.sheet, cx.cache, CLOSE_PX * cx.units_per_px);
        let point = Bounds { min: p, max: p };
        let (outer_box, outer) = all
            .iter()
            .filter(|(b, r)| b.contains(&point) && inside(r, p))
            .min_by(|a, b| area2(&a.1).abs().total_cmp(&area2(&b.1).abs()))?;
        // Rings inside the outer one that are not around the tap; of nested ones only the outermost.
        let within: Vec<&(Bounds, Vec<V2>)> = all
            .iter()
            .filter(|(b, r)| r != outer && outer_box.contains(b) && r.iter().all(|q| inside(outer, *q)))
            .filter(|(b, r)| !(b.contains(&point) && inside(r, p)))
            .collect();
        let holes = within
            .iter()
            .filter(|(b, r)| {
                !within.iter().any(|(ob, or)| or != r && ob.contains(b) && r.iter().all(|q| inside(or, *q)))
            })
            .map(|(_, r)| r.clone())
            .collect();
        Some(Region { boundary: outer.clone(), holes })
    }
}
