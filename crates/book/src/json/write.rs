//! Values to text, the same bytes every time: no whitespace, fields in the order given, the shortest number that
//! reads back exactly (non-finite numbers as `null`), and only `"`, `\` and control characters escaped.

use super::ToJson;

/// Text being written.
#[derive(Debug, Default)]
pub struct Out {
    text: String,
    /// The samples of strokes are written in steps, as the book says that is being written ([`crate::model::Strokes`]).
    pub(crate) in_steps: bool,
}

impl Out {
    /// For samples in steps.
    pub(crate) fn in_steps() -> Out {
        Out { text: String::new(), in_steps: true }
    }

    pub fn into_string(self) -> String {
        self.text
    }

    /// What is JSON already.
    pub(crate) fn done(&mut self, json: &str) {
        self.text.push_str(json);
    }

    pub fn null(&mut self) {
        self.text.push_str("null");
    }

    pub fn bool(&mut self, b: bool) {
        self.text.push_str(if b { "true" } else { "false" });
    }

    pub fn uint(&mut self, mut n: u64) {
        let mut digits = [0u8; 20];
        let mut i = digits.len();
        loop {
            i -= 1;
            digits[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.text.extend(digits[i..].iter().map(|&d| char::from(d)));
    }

    pub fn int(&mut self, n: i64) {
        if n < 0 {
            self.text.push('-');
        }
        self.uint(n.unsigned_abs());
    }

    /// The shortest decimal that reads back as `x`; `null` for NaN and the infinities, which JSON has no form for.
    pub fn float(&mut self, x: f64) {
        if x.is_finite() {
            self.text.push_str(zmij::Buffer::new().format_finite(x));
        } else {
            self.null();
        }
    }

    pub fn str(&mut self, s: &str) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        self.text.push('"');
        let mut run = 0;
        for (i, b) in s.bytes().enumerate() {
            let short = match b {
                b'"' => "\\\"",
                b'\\' => "\\\\",
                b'\n' => "\\n",
                b'\r' => "\\r",
                b'\t' => "\\t",
                0x08 => "\\b",
                0x0c => "\\f",
                0x00..=0x1f => "",
                _ => continue,
            };
            // `b` is ASCII, so the run before it is whole characters: `get` never fails here.
            self.text.push_str(s.get(run..i).unwrap_or_default());
            if short.is_empty() {
                self.text.push_str("\\u00");
                self.text.push(char::from(HEX[usize::from(b >> 4)]));
                self.text.push(char::from(HEX[usize::from(b & 0xf)]));
            } else {
                self.text.push_str(short);
            }
            run = i + 1;
        }
        self.text.push_str(s.get(run..).unwrap_or_default());
        self.text.push('"');
    }

    /// Starts an object; it is closed when the returned writer is dropped.
    pub fn obj(&mut self) -> Obj<'_> {
        self.text.push('{');
        Obj { out: self, first: true }
    }

    /// Writes an array.
    pub fn list<T: ToJson>(&mut self, items: &[T]) {
        self.text.push('[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.text.push(',');
            }
            item.write(self);
        }
        self.text.push(']');
    }
}

/// An object being written, closed on drop.
pub struct Obj<'a> {
    out: &'a mut Out,
    first: bool,
}

impl Obj<'_> {
    pub fn field(&mut self, key: &str, v: &dyn ToJson) -> &mut Self {
        if !self.first {
            self.out.text.push(',');
        }
        self.first = false;
        self.out.str(key);
        self.out.text.push(':');
        v.write(self.out);
        self
    }

    /// The field only when `keep`: how a field at its default is left out.
    pub fn field_if(&mut self, keep: bool, key: &str, v: &dyn ToJson) -> &mut Self {
        if keep { self.field(key, v) } else { self }
    }
}

impl Drop for Obj<'_> {
    fn drop(&mut self) {
        self.out.text.push('}');
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Value, from_str, parse, to_string};

    #[test]
    fn numbers_write_short_and_read_back_exactly() {
        let cases = [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (2.0, "2.0"),
            (0.1, "0.1"),
            (1e-7, "1e-7"),
            (1e21, "1e+21"),
            (5e-324, "5e-324"),
            (f64::MAX, "1.7976931348623157e+308"),
        ];
        for (x, text) in cases {
            assert_eq!(to_string(&x), text);
            assert_eq!(from_str::<f64>(text).map(f64::to_bits), Ok(x.to_bits()), "{text}");
        }
        assert_eq!(to_string(&f64::NAN), "null");
        assert_eq!(to_string(&[u64::MAX, 0]), "[18446744073709551615,0]");
        assert_eq!(to_string(&i32::MIN), "-2147483648");
    }

    #[test]
    fn every_float_bit_pattern_reads_back() {
        // A spread of exponents and mantissas, by a fixed walk through the bit patterns.
        let mut bits = 0x0123_4567_89ab_cdefu64;
        for _ in 0..20_000 {
            bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = f64::from_bits(bits);
            if x.is_finite() {
                let text = to_string(&x);
                assert_eq!(from_str::<f64>(&text).map(f64::to_bits), Ok(bits), "{text}");
            }
        }
    }

    #[test]
    fn strings_escape_only_what_they_must() {
        let s = "q\" b\\ n\n t\t r\r \u{8}\u{c}\u{1}\u{1f}\u{7f} / é 🙂";
        let text = to_string(s);
        assert_eq!(text, "\"q\\\" b\\\\ n\\n t\\t r\\r \\b\\f\\u0001\\u001f\u{7f} / é 🙂\"");
        assert_eq!(parse(&text), Ok(Value::Str(s.into())));
    }
}
