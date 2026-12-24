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

    /// A key strictly between `lo` and `hi`; `None` is the open end (0 below, 1 above). Each call adds at most one
    /// digit beyond the bounds' common part.
    pub fn between(lo: Option<&OrderKey>, hi: Option<&OrderKey>) -> Result<Self, OrderError> {
        if let (Some(l), Some(h)) = (lo, hi)
            && l >= h
        {
            return Err(OrderError::NotBelow);
        }
        if lo.is_none() && hi.is_none() {
            return Ok(Self::first());
        }
        let under = lo.is_none();
        let lo = lo.map_or(&[][..], |k| k.0.as_bytes());
        let mut hi = hi.map(|k| k.0.as_bytes());
        let digit = |s: &[u8], i: usize| s.get(i).and_then(|c| value(*c)).unwrap_or(0);
        let mut out = Vec::new();
        for i in 0.. {
            let d_lo = digit(lo, i);
            let d_hi = hi.map_or(BASE, |h| digit(h, i));
            if d_lo == d_hi {
                out.push(DIGITS[d_lo as usize]);
                continue;
            }
            if d_hi - d_lo > 1 {
                // Strictly between at this digit and never 0, so no trailing zero. Against an open end step by one
                // instead of halving, so appending (or prepending) adds a digit only every ~60 keys.
                let d = if hi.is_none() && under {
                    BASE - 1
                } else if hi.is_none() {
                    d_lo + 1
                } else if i >= lo.len() {
                    d_hi - 1
                } else {
                    (d_lo + d_hi) / 2
                };
                out.push(DIGITS[d as usize]);
                break;
            }
            // Adjacent digits: keep the lower one; from here on only the lower bound constrains.
            out.push(DIGITS[d_lo as usize]);
            hi = None;
        }
        // Digits are ASCII, so each byte is its char; `from_utf8(..).expect` would link error formatting.
        Ok(Self(out.into_iter().map(char::from).collect()))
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
