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

/// The places of these numbers from the least to the greatest, equal ones in their order, by `f64::total_cmp`. The numbers go
/// along with their places and are compared without a call, so a long list takes about a quarter of the time of [`sort_by`].
pub fn ranked(keys: impl Iterator<Item = f64>) -> Vec<usize> {
    // As whole numbers that stand in the same order.
    let whole = |x: f64| (x.to_bits() as i64) ^ ((((x.to_bits() as i64) >> 63) as u64) >> 1) as i64;
    merged(keys.enumerate().map(|(i, x)| (whole(x), i)).collect())
}

/// Sorts `v` by a number of each, as [`sort_by`] would by `f64::total_cmp`. The numbers are read once, in the order they lie in: a long
/// list of large elements is not gone through crosswise for each comparison, which waits for the memory.
pub fn sort_by_number<T>(v: &mut [T], number: impl Fn(&T) -> f64) {
    let order = ranked(v.iter().map(number));
    walk(order, &mut |a, b| v.swap(a, b));
}

fn merged(mut from: Vec<(i64, usize)>) -> Vec<usize> {
    let n = from.len();
    let mut to = from.clone();
    let mut width = if from.is_sorted_by_key(|k| k.0) { n } else { 1 };
    while width < n {
        for (from, to) in from.chunks(2 * width).zip(to.chunks_mut(2 * width)) {
            let (mut a, mut b) = from.split_at(width.min(from.len()));
            for slot in to {
                let of = if b.first().is_none_or(|b| a.first().is_some_and(|a| a.0 <= b.0)) { &mut a } else { &mut b };
                let Some((first, rest)) = of.split_first() else { break };
                (*slot, *of) = (*first, rest);
            }
        }
        std::mem::swap(&mut from, &mut to);
        width *= 2;
    }
    from.into_iter().map(|(_, i)| i).collect()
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

    /// Numbers of every kind, many of them equal, in lists of every length: as the other sort has them.
    #[test]
    fn numbers_are_ranked_as_they_are_sorted() {
        let some =
            [0.0, -0.0, 1.5, -1.5, 1e300, -1e300, 5e-324, -5e-324, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 2.0];
        let mut seed = 0x2545_f491_u32;
        for n in 0..90 {
            let keys: Vec<f64> = (0..n)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    some[seed as usize % some.len()]
                })
                .collect();
            let mut want: Vec<usize> = (0..n).collect();
            sort_by(&mut want, |a, b| keys[*a].total_cmp(&keys[*b]));
            assert_eq!(ranked(keys.iter().copied()), want, "n = {n}");
            let mut all: Vec<(f64, usize)> = keys.iter().copied().zip(0..).collect();
            sort_by_number(&mut all, |a| a.0);
            assert_eq!(all.iter().map(|a| a.1).collect::<Vec<_>>(), want, "n = {n}, moved");
            // And what is in order stays so.
            assert_eq!(ranked(want.iter().map(|i| keys[*i])), (0..n).collect::<Vec<_>>(), "n = {n}, in order");
        }
    }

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
