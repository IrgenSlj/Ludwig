//! Text to a [`Value`], refusing anything RFC 8259 does not allow: trailing commas, comments, leading zeros, bare
//! words, unescaped control characters, lone surrogates, numbers too large for an f64, text after the value.
//! Nesting is limited, so hostile input cannot exhaust the stack.

use super::{Error, Value};
use std::sync::Arc;

/// How deep arrays and objects may nest.
const DEPTH: u32 = 128;

/// How many names of fields are remembered.
const NAMES: usize = 64;

/// Reads one value, with nothing but whitespace around it.
pub fn parse(text: &str) -> Result<Value, Error> {
    let mut r = Reader { text, at: 0, depth: 0, names: [const { None }; NAMES] };
    let v = r.value()?;
    r.space();
    if r.at < text.len() {
        return Err(r.fail("trailing characters"));
    }
    Ok(v)
}

struct Reader<'a> {
    text: &'a str,
    /// Byte offset of the next character.
    at: usize,
    depth: u32,
    /// The names of fields read last, each at the place that its bytes give.
    names: [Option<Arc<str>>; NAMES],
}

impl Reader<'_> {
    fn fail(&self, what: &str) -> Error {
        Error::syntax(what, self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn eat(&mut self, b: u8) -> bool {
        let hit = self.peek() == Some(b);
        self.at += usize::from(hit);
        hit
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn value(&mut self) -> Result<Value, Error> {
        self.space();
        match self.peek() {
            None => Err(self.fail("unexpected end")),
            Some(b'{') => self.nested(Self::object),
            Some(b'[') => self.nested(Self::array),
            Some(b'"') => self.string().map(Value::Str),
            Some(b't') => self.word("true", Value::Bool(true)),
            Some(b'f') => self.word("false", Value::Bool(false)),
            Some(b'n') => self.word("null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(self.fail("expected a value")),
        }
    }

    fn nested(&mut self, read: fn(&mut Self) -> Result<Value, Error>) -> Result<Value, Error> {
        if self.depth == DEPTH {
            return Err(self.fail("nested too deeply"));
        }
        self.depth += 1;
        let v = read(self);
        self.depth -= 1;
        v
    }

    fn word(&mut self, word: &str, v: Value) -> Result<Value, Error> {
        if !self.text.as_bytes()[self.at..].starts_with(word.as_bytes()) {
            return Err(self.fail("expected a value"));
        }
        self.at += word.len();
        Ok(v)
    }

    fn array(&mut self) -> Result<Value, Error> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.eat(b']') {
            return Ok(Value::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.space();
            if self.eat(b']') {
                return Ok(Value::Arr(items));
            }
            if !self.eat(b',') {
                return Err(self.fail("expected `,` or `]`"));
            }
        }
    }

    fn object(&mut self) -> Result<Value, Error> {
        self.at += 1;
        let mut fields = Vec::new();
        self.space();
        if self.eat(b'}') {
            return Ok(Value::Obj(fields));
        }
        loop {
            self.space();
            if self.peek() != Some(b'"') {
                return Err(self.fail("expected a field name"));
            }
            let key = self.name()?;
            self.space();
            if !self.eat(b':') {
                return Err(self.fail("expected `:`"));
            }
            fields.push((key.into(), self.value()?));
            self.space();
            if self.eat(b'}') {
                return Ok(Value::Obj(fields));
            }
            if !self.eat(b',') {
                return Err(self.fail("expected `,` or `}`"));
            }
        }
    }

    /// The name of a field, from its opening quote: the same copy as where it was read before.
    fn name(&mut self) -> Result<Arc<str>, Error> {
        let (from, text) = (self.at + 1, self.text);
        let end = text.as_bytes().iter().skip(from).position(|b| matches!(b, b'"' | b'\\' | 0..0x20));
        let plain = end.and_then(|len| text.get(from..from + len)).filter(|n| text.as_bytes()[from + n.len()] == b'"');
        let Some(plain) = plain else { return self.string().map(Arc::from) };
        self.at = from + plain.len() + 1;
        let place = plain.bytes().fold(plain.len(), |n, b| n.wrapping_mul(31).wrapping_add(usize::from(b))) % NAMES;
        let known = &mut self.names[place];
        match known {
            Some(name) if **name == *plain => Ok(name.clone()),
            _ => Ok(known.insert(plain.into()).clone()),
        }
    }

    /// A string, from its opening quote.
    fn string(&mut self) -> Result<String, Error> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let run = self.at;
            while self.peek().is_some_and(|b| b != b'"' && b != b'\\' && b >= 0x20) {
                self.at += 1;
            }
            // The run ends at an ASCII byte or the end, so it is whole characters; `get` never fails here and links no
            // slicing panic into the module.
            out.push_str(self.text.get(run..self.at).unwrap_or_default());
            match self.peek() {
                None => return Err(self.fail("unterminated string")),
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    out.push(self.escape()?);
                }
                Some(_) => return Err(self.fail("control character in a string")),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        let c = match self.peek() {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                self.at += 1;
                return self.unicode();
            }
            _ => return Err(self.fail("unknown escape")),
        };
        self.at += 1;
        Ok(c)
    }

    /// The four hex digits after `\u`, and a second escape after a leading surrogate.
    fn unicode(&mut self) -> Result<char, Error> {
        let first = self.hex4()?;
        let code = match first {
            0xd800..=0xdbff => {
                if !(self.eat(b'\\') && self.eat(b'u')) {
                    return Err(self.fail("lone surrogate"));
                }
                let second = self.hex4()?;
                if !(0xdc00..=0xdfff).contains(&second) {
                    return Err(self.fail("lone surrogate"));
                }
                0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)
            }
            _ => first,
        };
        char::from_u32(code).ok_or_else(|| self.fail("lone surrogate"))
    }

    fn hex4(&mut self) -> Result<u32, Error> {
        let mut n = 0;
        for _ in 0..4 {
            let d = self.peek().and_then(|b| char::from(b).to_digit(16));
            let d = d.ok_or_else(|| self.fail("expected four hex digits"))?;
            n = n * 16 + d;
            self.at += 1;
        }
        Ok(n)
    }

    fn digits(&mut self) -> bool {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at > start
    }

    /// `-? (0 | [1-9][0-9]*) (. [0-9]+)? ([eE] [+-]? [0-9]+)?`, then read as an integer where it is one.
    fn number(&mut self) -> Result<Value, Error> {
        let start = self.at;
        let negative = self.eat(b'-');
        if !self.eat(b'0') && !self.digits() {
            return Err(self.fail("expected a digit"));
        }
        let mut whole = true;
        if self.eat(b'.') {
            whole = false;
            if !self.digits() {
                return Err(self.fail("expected a digit"));
            }
        }
        if self.eat(b'e') || self.eat(b'E') {
            whole = false;
            let _ = self.eat(b'+') || self.eat(b'-');
            if !self.digits() {
                return Err(self.fail("expected a digit"));
            }
        }
        let text = self.text.get(start..self.at).unwrap_or_default();
        if whole && !negative {
            if let Ok(u) = text.parse::<u64>() {
                return Ok(Value::Uint(u));
            }
        } else if whole {
            // `-0` stays a float, so that it keeps its sign.
            if let Ok(i) = text.parse::<i64>().map_err(drop).and_then(|i| if i < 0 { Ok(i) } else { Err(()) }) {
                return Ok(Value::Int(i));
            }
        }
        super::decimal::parse(text).map(Value::Float).ok_or_else(|| Error::syntax("number out of range", start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bad(text: &str) -> String {
        parse(text).unwrap_err().to_string()
    }

    #[test]
    fn reads_every_kind_of_value() {
        let v =
            parse(" {\"a\": [true, false, null, 0, -7, 1.5e3, \"x\\n\\u00e9\\ud83d\\ude42\"], \"b\": {}} ").unwrap();
        let a = v.get("a").and_then(Value::as_array).unwrap();
        assert_eq!(a[..3], [Value::Bool(true), Value::Bool(false), Value::Null]);
        assert_eq!(a[3..6], [Value::Uint(0), Value::Int(-7), Value::Float(1500.0)]);
        assert_eq!(a[6], Value::Str("x\né🙂".into()));
        assert_eq!(v.get("b"), Some(&Value::Obj(vec![])));
    }

    #[test]
    fn numbers_keep_integers_exact_and_the_sign_of_zero() {
        assert_eq!(parse("18446744073709551615"), Ok(Value::Uint(u64::MAX)));
        assert_eq!(parse("-9223372036854775808"), Ok(Value::Int(i64::MIN)));
        assert_eq!(parse("18446744073709551616"), Ok(Value::Float(18446744073709551616.0)));
        let Ok(Value::Float(z)) = parse("-0") else { panic!("-0 is a float") };
        assert!(z == 0.0 && z.is_sign_negative());
        assert_eq!(parse("5e-324"), Ok(Value::Float(5e-324)));
        assert_eq!(parse("0.1"), Ok(Value::Float(0.1)));
    }

    #[test]
    fn refuses_what_is_not_json() {
        for text in [
            "",
            "[1,]",
            "{\"a\":1,}",
            "01",
            "1.",
            ".5",
            "+1",
            "1e",
            "-",
            "NaN",
            "Infinity",
            "'a'",
            "tru",
            "[1] x",
            "{a:1}",
            "\"a",
            "\"\\x\"",
            "\"\\ud800\"",
            "\"\\udc00\"",
            "\"\t\"",
            "1e999",
            "[1 2]",
            "{\"a\" 1}",
        ] {
            assert!(parse(text).is_err(), "{text:?} was read");
        }
        assert_eq!(bad("[1,]"), "expected a value at byte 3");
        assert_eq!(bad("1e999"), "number out of range at byte 0");
    }

    /// More names than are remembered, each twice, so that many share a place; and one that is written in two ways.
    #[test]
    fn a_name_is_read_the_same_wherever_it_stands() {
        let names: Vec<String> = (0..3 * NAMES).map(|n| format!("name{n}")).collect();
        let one = names.iter().enumerate().map(|(n, name)| format!("\"{name}\":{n}")).collect::<Vec<_>>().join(",");
        let v = parse(&format!("[{{{one}}},{{{one}}}]")).unwrap();
        for object in v.as_array().unwrap() {
            for (n, name) in names.iter().enumerate() {
                assert_eq!(object.get(name), Some(&Value::Uint(n as u64)), "{name}");
            }
        }
        let v = parse(r#"[{"é":1,"":2},{"\u00e9":3,"":4}]"#).unwrap();
        let [a, b] = v.as_array().unwrap() else { panic!("two objects") };
        assert_eq!([a.get("é"), a.get("")], [Some(&Value::Uint(1)), Some(&Value::Uint(2))]);
        assert_eq!([b.get("é"), b.get("")], [Some(&Value::Uint(3)), Some(&Value::Uint(4))]);
        assert!(parse("{\"a\tb\":1}").is_err() && parse("{\"a").is_err() && parse("{\"a\\\":1}").is_err());
    }

    #[test]
    fn nesting_is_limited() {
        let deep = |n: usize| "[".repeat(n) + &"]".repeat(n);
        assert!(parse(&deep(DEPTH as usize)).is_ok());
        assert_eq!(parse(&deep(DEPTH as usize + 1)).unwrap_err().to_string(), "nested too deeply at byte 128");
    }
}
