//! Decimal text to the nearest `f64`, ties to even: how the reader turns a JSON number into a float.
//!
//! The standard parser carries a table of powers of ten that is 10 KB gzip of the pad's module; this one needs
//! none. A number with few digits and a small power of ten is one exact product or quotient of two exact floats,
//! so it is rounded once. Any other number is estimated from its leading bits, and the estimate is then corrected
//! by comparing the number with the midpoints between the estimate and its neighbours. The comparison is exact,
//! on whole numbers. It is slower than the standard parser and gives the same bits (tests compare the two).

use std::cmp::Ordering;

/// The `f64` nearest the number `text` spells (`-? digits (. digits)? ([eE] [+-]? digits)?`, as the reader has
/// checked), or `None` past the largest finite one.
pub(crate) fn parse(text: &str) -> Option<f64> {
    let (negative, text) = match text.strip_prefix('-') {
        Some(t) => (true, t),
        None => (false, text),
    };
    if let Some((w, e)) = short(text)
        && e.abs() <= 22
    {
        let x = few(w, e);
        return Some(if negative { -x } else { x });
    }
    let (mantissa, exp) = text.split_once(['e', 'E']).unwrap_or((text, ""));
    let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = || whole.bytes().chain(frac.bytes()).map(|b| u32::from(b - b'0'));
    // The significant digits are `n` after `lead` zeros; their value is scaled by 10^e.
    let lead = digits().take_while(|d| *d == 0).count();
    let trail = digits().rev().take_while(|d| *d == 0).count();
    let total = whole.len() + frac.len();
    let x = if lead == total {
        0.0
    } else {
        let n = total - lead - trail;
        let e = power(exp.as_bytes()) - frac.len() as i64 + trail as i64;
        nearest(|| digits().skip(lead).take(n), n, e)?
    };
    Some(if negative { -x } else { x })
}

/// The digits as one whole number and the power of ten it is scaled by, found in one pass, for a number of at most 19 digits
/// after its first zeros: nearly all there are in a file.
fn short(text: &str) -> Option<(u64, i64)> {
    let bytes = text.as_bytes();
    let (mut w, mut n, mut after, mut point) = (0_u64, 0, 0, 0);
    for (i, b) in bytes.iter().enumerate() {
        match b {
            b'.' => point = 1,
            b'e' | b'E' => return Some((w, power(bytes.get(i + 1..)?) - after)),
            _ => {
                n += i32::from(w > 0);
                // Eighteen after the first one.
                if n > 18 {
                    return None;
                }
                w = w * 10 + u64::from(b - b'0');
                after += point;
            }
        }
    }
    Some((w, -after))
}

/// An exponent's value, held within ±2^32 (far past any finite float).
fn power(exp: &[u8]) -> i64 {
    // Bytes, not text: slicing text can fail on a character boundary, and its message links string escaping.
    let (negative, digits) = match exp {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        all => (false, all),
    };
    let p = digits.iter().fold(0, |p: i64, b| (p * 10 + i64::from(b - b'0')).min(1 << 32));
    if negative { -p } else { p }
}

/// The float nearest `w × 10^e`, where `w` is the `n` digits given, the first not zero.
fn nearest<I: Iterator<Item = u32>>(digits: impl Fn() -> I, n: usize, e: i64) -> Option<f64> {
    // The number lies in [10^(m-1), 10^m): below 10^-324 it is nearer 0 than the least float, from 10^309 past the
    // greatest.
    let m = e + n as i64;
    if m <= -324 {
        return Some(0.0);
    }
    if m > 309 {
        return None;
    }
    if n <= 19 && e.abs() <= 22 {
        return Some(few(digits().fold(0, |w: u64, d| w * 10 + u64::from(d)), e));
    }
    let w = digits().fold(Big::default(), |mut w, d| {
        w.mul_add(10, d);
        w
    });
    // Estimate w·5^e / 1 or w / 5^-e from their leading bits, times 2^e.
    let (mut top, mut bottom) = (w.clone(), Big::from(1));
    if e >= 0 {
        top.mul_pow5(e)
    } else {
        bottom.mul_pow5(-e)
    }
    let ((t, kt), (b, kb)) = (top.lead(), bottom.lead());
    correct(times_pow2(t / b, e + kt - kb).min(f64::MAX), &|a, b| against(&w, e, a, b))
}

/// The float nearest `w × 10^e`, for `e` within ±22.
fn few(w: u64, e: i64) -> f64 {
    // 10^k is a float up to 10^22, and so is w up to 2^53: then one operation rounds once and is exact. A larger
    // w is rounded first, which leaves the result within an ulp or so, to be corrected.
    let p = (0..e.abs()).fold(1.0, |p, _| p * 10.0);
    let x = w as f64;
    let z = if e < 0 { x / p } else { x * p };
    if w <= 1 << 53 { z } else { correct(z, &|a, b| small(w, e, a, b)).unwrap_or(z) }
}

/// The float nearest the number from an estimate `z`: steps to a neighbour while the number lies past the midpoint
/// between them (`against` compares it with the midpoint of two neighbours); on a midpoint the even one wins.
fn correct(mut z: f64, against: &dyn Fn(f64, f64) -> Ordering) -> Option<f64> {
    let odd = |z: f64| z.to_bits() & 1 == 1;
    loop {
        let up = f64::from_bits(z.to_bits() + 1);
        let c = against(z, up);
        if c == Ordering::Greater || (c == Ordering::Equal && odd(z)) {
            if z == f64::MAX {
                return None;
            }
            z = up;
            continue;
        }
        if z > 0.0 {
            let down = f64::from_bits(z.to_bits() - 1);
            let c = against(down, z);
            if c == Ordering::Less || (c == Ordering::Equal && odd(z)) {
                z = down;
                continue;
            }
        }
        return Some(z);
    }
}

/// `x · 2^k`, in steps that stay within the float range where the result does.
fn times_pow2(mut x: f64, mut k: i64) -> f64 {
    let pow2 = |k: i64| f64::from_bits(((1023 + k) as u64) << 52);
    while k > 1000 {
        x *= pow2(1000);
        k -= 1000;
    }
    while k < -1000 {
        x *= pow2(-1000);
        k += 1000;
    }
    x * pow2(k)
}

/// A non-negative float as `m · 2^q`; infinity gives 2^1024, the float that would follow the greatest.
fn parts(x: f64) -> (u64, i64) {
    let bits = x.to_bits();
    let (exp, frac) = ((bits >> 52) as i64, bits & ((1 << 52) - 1));
    if exp == 0 { (frac, -1074) } else { (frac | 1 << 52, exp - 1075) }
}

/// The midpoint of the neighbouring floats `a` < `b` as `k · 2^q`. Their exponents differ by one at most, so `k`
/// fits.
fn midpoint(a: f64, b: f64) -> (u64, i64) {
    let ((ma, qa), (mb, qb)) = (parts(a), parts(b));
    let low = qa.min(qb);
    ((ma << (qa - low)) + (mb << (qb - low)), low - 1)
}

/// How `w · 10^e` compares with the midpoint of `a` and `b`, for `w` below 2^64 and `e` within ±22, in 128 bits:
/// `w · 5^e` and `k · 5^-e` stay below 2^116, and a shift past 128 bits decides the comparison by itself.
fn small(w: u64, e: i64, a: f64, b: f64) -> Ordering {
    let (k, q) = midpoint(a, b);
    let p = u128::from(5_u64.pow(e.unsigned_abs() as u32));
    let (l, r) = if e >= 0 { (u128::from(w) * p, u128::from(k)) } else { (u128::from(w), u128::from(k) * p) };
    // l · 2^e against r · 2^q.
    let s = e - q;
    if s >= 0 {
        if s > i64::from(l.leading_zeros()) { Ordering::Greater } else { (l << s).cmp(&r) }
    } else if -s > i64::from(r.leading_zeros()) {
        Ordering::Less
    } else {
        l.cmp(&(r << -s))
    }
}

/// How `w · 10^e` compares with the midpoint of `a` and `b`, exactly, for any `w` and `e`.
fn against(w: &Big, e: i64, a: f64, b: f64) -> Ordering {
    let (k, q) = midpoint(a, b);
    let (mut left, mut right) = (w.clone(), Big::from(k));
    if e >= 0 {
        left.mul_pow5(e)
    } else {
        right.mul_pow5(-e)
    }
    if e >= q {
        left.shl(e - q)
    } else {
        right.shl(q - e)
    }
    left.cmp(&right)
}

/// A whole number: 32-bit limbs, least first, with no zero limb on top.
#[derive(Clone, Default, PartialEq, Eq)]
struct Big(Vec<u32>);

impl From<u64> for Big {
    fn from(x: u64) -> Big {
        let mut b = Big(vec![x as u32, (x >> 32) as u32]);
        if b.0[1] == 0 {
            b.0.pop();
            if b.0[0] == 0 {
                b.0.pop();
            }
        }
        b
    }
}

impl Big {
    /// `self · k + add`.
    fn mul_add(&mut self, k: u32, add: u32) {
        let mut carry = u64::from(add);
        for limb in &mut self.0 {
            let x = u64::from(*limb) * u64::from(k) + carry;
            *limb = x as u32;
            carry = x >> 32;
        }
        if carry > 0 {
            self.0.push(carry as u32);
        }
    }

    /// `self · 5^k`, by 5^13 (the most that fits a limb) at a time.
    fn mul_pow5(&mut self, mut k: i64) {
        while k > 0 {
            let s = k.min(13);
            self.mul_add(5u32.pow(s as u32), 0);
            k -= s;
        }
    }

    /// `self · 2^k`.
    fn shl(&mut self, k: i64) {
        let bits = (k % 32) as u32;
        if bits > 0 {
            let mut carry = 0;
            for limb in &mut self.0 {
                let x = (u64::from(*limb) << bits) | carry;
                *limb = x as u32;
                carry = x >> 32;
            }
            if carry > 0 {
                self.0.push(carry as u32);
            }
        }
        let mut v = vec![0; (k / 32) as usize];
        v.extend_from_slice(&self.0);
        self.0 = v;
    }

    /// The top three limbs as a float, and the power of two they stand for: the number is about `x · 2^k`.
    fn lead(&self) -> (f64, i64) {
        let k = self.0.len().saturating_sub(3);
        let x = self.0[k..].iter().rev().fold(0.0, |x, &l| x * 4_294_967_296.0 + f64::from(l));
        (x, 32 * k as i64)
    }

    fn cmp(&self, other: &Big) -> Ordering {
        self.0.len().cmp(&other.0.len()).then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A float of every kind: small integers, decimals of every length, subnormals and the extremes, from a
    /// fixed generator so the run is the same everywhere.
    fn floats(count: usize) -> impl Iterator<Item = f64> {
        let mut s = 0x9e37_79b9_7f4a_7c15_u64;
        (0..count).map(move |i| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            match i % 4 {
                // Any bits that are a finite float.
                0 => Some(f64::from_bits(s >> 1)).filter(|x| x.is_finite()).unwrap_or(f64::MAX),
                // A length in mm with a few decimals, as a hand draws.
                1 => (s % 10_000_000) as f64 / 1000.0,
                // Near 1, where most coordinates' ratios are.
                2 => f64::from_bits((1023 << 52) | (s >> 12)),
                // Subnormal.
                _ => f64::from_bits(s >> 12),
            }
        })
    }

    fn same(text: &str) {
        let want = text.parse::<f64>().ok().filter(|x| x.is_finite());
        assert_eq!(parse(text).map(f64::to_bits), want.map(f64::to_bits), "{text}");
    }

    #[test]
    fn every_float_written_shortest_or_long_reads_back_to_its_bits() {
        for x in floats(20_000) {
            for text in [format!("{x}"), format!("{x:e}"), format!("{:e}", -x), format!("{x:.25e}")] {
                same(&text);
            }
        }
    }

    #[test]
    fn decimals_of_any_length_and_power_round_as_the_standard_parser_does() {
        let mut s = 7_u64;
        for _ in 0..20_000 {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let n = 1 + (s >> 59) as usize + (s >> 40) as usize % 3 * 10;
            let digits: String = (0..n).map(|i| char::from(b'0' + ((s >> (i % 50)) % 10) as u8)).collect();
            let e = (s >> 20) as i64 % 700 - 350;
            same(&format!("{digits}e{e}"));
            same(&format!("0.{digits}e{e}"));
            // Up to 19 digits and a power within ±22: compared in 128 bits, ties included (`as` rounds to even).
            let w = s >> (s % 11);
            same(&format!("{w}e{}", (s >> 32) as i64 % 45 - 22));
            assert_eq!(parse(&w.to_string()), Some(w as f64), "{w}");
        }
    }

    #[test]
    fn the_edges_of_the_range_and_the_known_hard_cases() {
        for text in [
            "0",
            "-0",
            "0.000e7",
            "1e-400",
            "1e400",
            "5e-324",
            "2.4703282292062327e-324",
            "2.4703282292062328e-324",
            "4.9406564584124654e-324",
            "2.2250738585072011e-308",
            "2.2250738585072012e-308",
            "2.2250738585072014e-308",
            "1.7976931348623157e308",
            "1.7976931348623158e308",
            "1.7976931348623159e308",
            "9007199254740993",
            "9007199254740995",
            "18446744073709551616",
            "0.1",
            "0.30000000000000004",
            "123456789012345678901234567890",
            "1e22",
            "1e23",
            "8.98846567431158e307",
            "1448997445238699",
            "7.3177701707893310e+15",
            "0.000000000000000000000000000000000000000000001e-280",
            "100000000000000000000000000000000000000000e-350",
        ] {
            same(text);
        }
    }

    /// The exact decimal of `k · 2^q`, digits and power of ten.
    fn exact(k: u64, q: i64) -> (String, i64) {
        let mut b = Big::from(k);
        let e = if q < 0 {
            b.mul_pow5(-q);
            q
        } else {
            b.shl(q);
            0
        };
        let mut digits = Vec::new();
        while !b.0.is_empty() {
            let mut rem = 0_u64;
            for limb in b.0.iter_mut().rev() {
                let x = (rem << 32) | u64::from(*limb);
                *limb = (x / 10) as u32;
                rem = x % 10;
            }
            while b.0.last() == Some(&0) {
                b.0.pop();
            }
            digits.push(char::from(b'0' + rem as u8));
        }
        (digits.into_iter().rev().collect(), e)
    }

    #[test]
    fn a_midpoint_goes_to_the_even_neighbour_and_a_hair_either_side_to_the_nearer() {
        for x in floats(4_000).filter(|x| *x < f64::MAX) {
            let up = f64::from_bits(x.to_bits() + 1);
            let (k, q) = midpoint(x, up);
            let (digits, e) = exact(k, q);
            let even = if x.to_bits() & 1 == 0 { x } else { up };
            assert_eq!(parse(&format!("{digits}e{e}")), Some(even), "{x:e} midpoint");
            assert_eq!(parse(&format!("{digits}1e{}", e - 1)), Some(up), "{x:e} above");
            if e < 0 {
                // An odd multiple of 5^k ends in 5: 4 then nines lies a hair below.
                let below = format!("{}49999e{}", &digits[..digits.len() - 1], e - 4);
                assert_eq!(parse(&below), Some(x), "{x:e} below");
            }
        }
    }
}
