//! Order keys: strings that sort like fractions in (0, 1), written in base 62 (`0-9A-Za-z`, ascending in ASCII).
//! A key that sorts strictly between any two keys always exists, so inserting never renumbers neighbours and two
//! peers inserting at the same place only need a tie-break (the item id).
//!
//! A key is non-empty, uses only the 62 digits and never ends in `0` (a trailing zero would equal the shorter key).

use crate::json::{Error, FromJson, Out, ToJson, Value};

const DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BASE: u8 = 62;

/// A valid order key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrderKey(String);

/// Why a key or a pair of bounds was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderError {
    Empty,
    BadDigit(char),
    TrailingZero,
    /// The lower bound is not below the upper bound.
    NotBelow,
}

impl std::fmt::Display for OrderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OrderError::Empty => write!(f, "order key is empty"),
            // The code point, not `{c:?}`: escaping a char links Unicode tables into the pad.
            OrderError::BadDigit(c) => {
                write!(f, "order key has a character outside 0-9A-Za-z: U+{:04X}", u32::from(*c))
            }
            OrderError::TrailingZero => write!(f, "order key ends in 0"),
            OrderError::NotBelow => write!(f, "lower order key is not below the upper one"),
        }
    }
}

impl std::error::Error for OrderError {}

fn value(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'Z' => Some(c - b'A' + 10),
        b'a'..=b'z' => Some(c - b'a' + 36),
        _ => None,
    }
}

impl OrderKey {
    pub fn parse(s: &str) -> Result<Self, OrderError> {
        if s.is_empty() {
            return Err(OrderError::Empty);
        }
        if let Some(c) = s.chars().find(|c| !c.is_ascii() || value(*c as u8).is_none()) {
            return Err(OrderError::BadDigit(c));
        }
        if s.ends_with('0') {
            return Err(OrderError::TrailingZero);
        }
        Ok(Self(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The middle key, for the first item of an empty sheet.
    pub fn first() -> Self {
        Self("V".to_owned())
    }

    /// A key strictly between `lo` and `hi`; `None` is the open end (0 below, 1 above). However many keys follow one another at one place, a key stays
    /// short: 100,000 of them have at most 7 digits more than that place.
    pub fn between(lo: Option<&OrderKey>, hi: Option<&OrderKey>) -> Result<Self, OrderError> {
        if let (Some(l), Some(h)) = (lo, hi)
            && l >= h
        {
            return Err(OrderError::NotBelow);
        }
        let digits_of = |key: Option<&OrderKey>| -> Vec<u8> {
            key.map_or(Vec::new(), |k| k.0.bytes().filter_map(value).collect())
        };
        let (low, high) = (digits_of(lo), digits_of(hi));
        let digits = match (lo, hi) {
            (None, None) => return Ok(Self::first()),
            (_, None) => above(&low),
            (None, _) => below(&high),
            _ => {
                let digit = |i: usize| low.get(i).copied().unwrap_or(0);
                // They differ somewhere, as `hi` is above.
                let at = (0..high.len()).find(|i| digit(*i) != high[*i]).unwrap_or(0);
                let (d_lo, d_hi) = (digit(at), high[at]);
                if at >= low.len() {
                    // The upper one goes on where the lower one ends: nothing but that end is under it.
                    let under = below(high.get(low.len()..).unwrap_or_default());
                    return Ok(Self::of(low.into_iter().chain(under)));
                }
                let mut out: Vec<u8> = (0..at).map(digit).collect();
                if d_hi - d_lo > 1 {
                    out.push((d_lo + d_hi) / 2);
                } else {
                    out.push(d_lo); // from here on only the lower one bounds it
                    out.extend(above(low.get(at + 1..).unwrap_or_default()));
                }
                out
            }
        };
        Ok(Self::of(digits.into_iter()))
    }

    /// Digits are ASCII, so each byte is its char; `from_utf8(..).expect` would link error formatting.
    fn of(digits: impl Iterator<Item = u8>) -> Self {
        Self(digits.map(|d| char::from(DIGITS[usize::from(d)])).collect())
    }
}

/// How many digits are counted in, where so many at the start are used up: 1, 3, 6, 11, and 5 more each time. So 28 keys after the first have one digit,
/// some 3,800 have three, and 238,000 have six.
fn block(used: usize) -> usize {
    let mut n = 1;
    while n <= used {
        n += (n / 2 + 2).min(5);
    }
    n
}

/// The digits counted in after those that are used up, which are all `end`.
fn counted(key: &[u8], end: u8) -> Vec<u8> {
    let used = key.iter().take_while(|d| **d == end).count();
    (0..block(used)).map(|i| key.get(i).copied().unwrap_or(0)).collect()
}

/// The next one above, with nothing over it.
fn above(key: &[u8]) -> Vec<u8> {
    let mut out = counted(key, BASE - 1);
    for d in out.iter_mut().rev() {
        *d = (*d + 1) % BASE;
        if *d > 0 {
            break;
        }
    }
    if let Some(last) = out.last_mut() {
        *last = (*last).max(1); // a key ends in no zero
    }
    out
}

/// The next one below, with nothing under it.
fn below(key: &[u8]) -> Vec<u8> {
    let mut out = counted(key, 0);
    loop {
        for d in out.iter_mut().rev() {
            *d = (*d + BASE - 1) % BASE;
            if *d < BASE - 1 {
                break;
            }
        }
        if out.iter().all(|d| *d == 0) {
            let n = block(out.len()); // no key: it takes more digits
            out = (0..n).map(|i| key.get(i).copied().unwrap_or(0)).collect();
        } else if out.last() != Some(&0) {
            return out;
        } // else once more, as a key ends in no zero
    }
}

impl TryFrom<String> for OrderKey {
    type Error = OrderError;
    fn try_from(s: String) -> Result<Self, OrderError> {
        Self::parse(&s)
    }
}

impl From<OrderKey> for String {
    fn from(k: OrderKey) -> Self {
        k.0
    }
}

impl ToJson for OrderKey {
    fn write(&self, out: &mut Out) {
        out.str(&self.0);
    }
}

impl FromJson for OrderKey {
    fn read(v: &Value) -> Result<Self, Error> {
        Self::parse(&String::read(v)?).map_err(|e| Error::new(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(s: &str) -> OrderKey {
        OrderKey::parse(s).unwrap()
    }

    /// However a book is drawn, its keys stay short: one after another, one before another, and at one place between two (10.5).
    #[test]
    fn a_hundred_thousand_in_a_row_stay_short() {
        let long = "z".repeat(244) + "5"; // from a book of before
        for (lo, hi) in [(None, None), (Some("V"), Some("W")), (Some("V"), Some("V01")), (Some(long.as_str()), None)] {
            let (lo, hi) = (lo.map(k), hi.map(k));
            let most = [&lo, &hi].into_iter().flatten().map(|k| k.as_str().len()).max().unwrap_or(0) + 7;
            let (mut up, mut down) = (lo.clone(), hi.clone());
            for _ in 0..100_000 {
                let next = OrderKey::between(up.as_ref(), hi.as_ref()).unwrap();
                assert!(up.as_ref().is_none_or(|k| *k < next) && hi.as_ref().is_none_or(|k| next < *k), "{next:?}");
                up = Some(next);
                let next = OrderKey::between(lo.as_ref(), down.as_ref()).unwrap();
                assert!(down.as_ref().is_none_or(|k| next < *k) && lo.as_ref().is_none_or(|k| *k < next), "{next:?}");
                down = Some(next);
            }
            for key in [up, down].into_iter().flatten() {
                assert!(key.as_str().len() <= most && OrderKey::parse(key.as_str()).is_ok(), "{key:?}, at most {most}");
            }
        }
    }

    #[test]
    fn appending_stays_ordered_and_short() {
        let mut keys = vec![OrderKey::first()];
        for _ in 0..1000 {
            let next = OrderKey::between(keys.last(), None).unwrap();
            assert!(&next > keys.last().unwrap());
            keys.push(next);
        }
        assert!(keys.iter().all(|k| k.as_str().len() <= 20), "{:?}", keys.last());
    }

    #[test]
    fn prepending_stays_ordered_and_short() {
        let mut key = OrderKey::first();
        for _ in 0..1000 {
            let next = OrderKey::between(None, Some(&key)).unwrap();
            assert!(next < key && OrderKey::parse(next.as_str()).is_ok());
            key = next;
        }
        assert!(key.as_str().len() <= 20, "{key:?}");
    }

    #[test]
    fn between_close_neighbours() {
        for (lo, hi) in [("1", "2"), ("01", "02"), ("V", "V1"), ("z", "zz"), ("0001", "001")] {
            let m = OrderKey::between(Some(&k(lo)), Some(&k(hi))).unwrap();
            assert!(k(lo) < m && m < k(hi), "{lo} < {} < {hi}", m.as_str());
            assert!(!m.as_str().ends_with('0'));
        }
        assert!(OrderKey::between(None, Some(&k("01"))).unwrap() < k("01"));
    }

    #[test]
    fn refuses_bad_keys_and_bounds() {
        assert_eq!(OrderKey::parse(""), Err(OrderError::Empty));
        assert_eq!(OrderKey::parse("a0"), Err(OrderError::TrailingZero));
        assert_eq!(OrderKey::parse("a-"), Err(OrderError::BadDigit('-')));
        assert_eq!(OrderKey::between(Some(&k("b")), Some(&k("a"))), Err(OrderError::NotBelow));
    }
}
