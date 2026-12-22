//! One stable sort for every 2D crate.
//!
//! The standard sorts compile once per element type and comparison: six element types cost the pad's module about
//! 30 KB, and the 2D kernel's own sorts about 12 KB more of the drafting module. This sorts
//! positions through one comparison object, so the module carries one merge sort; per type it adds only the small
//! step that puts the elements where the positions say. Input already in order (a book after one edit) costs one
//! pass of comparisons and no moves.

use std::cmp::Ordering;

/// Sorts `v` by `cmp`, keeping equal elements in their order.
pub fn sort_by<T>(v: &mut [T], cmp: impl Fn(&T, &T) -> Ordering) {
    let Some(order) = positions(v.len(), &|a, b| cmp(&v[a], &v[b])) else { return };
    walk(order, &mut |a, b| v.swap(a, b));
}

/// Slot `i` takes the element at `order[i]`: each cycle of the permutation is walked once, by swaps.
#[inline(never)]
fn walk(mut order: Vec<usize>, swap: &mut dyn FnMut(usize, usize)) {
    for i in 0..order.len() {
        let mut j = i;
        loop {
            let next = order[j];
            order[j] = j;
            if next == i {
                break;
            }
            swap(j, next);
            j = next;
        }
    }
}

/// The positions of `n` elements in sorted order, or `None` when they are in order already: a bottom-up merge sort,
/// stable because a tie takes the left run first.
fn positions(n: usize, cmp: &dyn Fn(usize, usize) -> Ordering) -> Option<Vec<usize>> {
    if (1..n).all(|k| cmp(k - 1, k) != Ordering::Greater) {
        return None;
    }
    let mut from: Vec<usize> = (0..n).collect();
    let mut to = vec![0; n];
    let mut width = 1;
    while width < n {
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (lo + 2 * width).min(n);
            let (mut a, mut b) = (lo, mid);
            for slot in &mut to[lo..hi] {
                let left = a < mid && (b >= hi || cmp(from[a], from[b]) != Ordering::Greater);
                if left {
                    *slot = from[a];
                    a += 1;
                } else {
                    *slot = from[b];
                    b += 1;
                }
            }
            lo = hi;
        }
        std::mem::swap(&mut from, &mut to);
        width *= 2;
    }
    Some(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sorts_like_the_standard_stable_sort() {
        // A fixed scramble of many lengths, with ties, against the standard sort.
        let mut seed = 0x2545_f491_u32;
        for n in 0..70 {
            let v: Vec<(u32, usize)> = (0..n)
                .map(|i| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    (seed % 7, i)
                })
                .collect();
            let (mut ours, mut std) = (v.clone(), v);
            sort_by(&mut ours, |a, b| a.0.cmp(&b.0));
            #[allow(clippy::disallowed_methods)] // the standard sort is the reference here
            std.sort_by_key(|a| a.0);
            assert_eq!(ours, std, "n = {n}");
        }
    }

    #[test]
    fn sorted_input_is_left_alone() {
        let mut v = vec![1, 2, 2, 3];
        sort_by(&mut v, |a: &i32, b| a.cmp(b));
        assert_eq!(v, [1, 2, 2, 3]);
        let mut r = vec![3, 2, 1];
        sort_by(&mut r, |a: &i32, b| a.cmp(b));
        assert_eq!(r, [1, 2, 3]);
    }
}
