//! The text of a STEP file as its numbered lines, each with what stands in its brackets (ISO 10303-21). What a line means is no
//! matter here.

use super::read::Unread;
use ludwig_math::sorted::sort_by;

/// One thing in a line's brackets.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value<'a> {
    /// Another line, by its number.
    Line(usize),
    Number(f64),
    Text(String),
    /// One word of a few, as `.T.`.
    Word(&'a str),
    List(Vec<Value<'a>>),
    /// A value told with its kind, as `LENGTH_MEASURE(1.)`.
    Told(&'a str, Vec<Value<'a>>),
    /// `$` or `*`: not given, or it follows from the rest.
    Nothing,
}

/// A numbered line: what it is, with its values. One that is several things at once has a part for each.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line<'a> {
    pub id: usize,
    pub parts: Vec<(&'a str, Vec<Value<'a>>)>,
}

/// Lists in lists in lists: a file goes no deeper than a few.
const DEEP: usize = 32;

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

/// The lines of a file in the order of their numbers.
pub(super) fn lines(text: &str) -> Result<Vec<Line<'_>>, Unread> {
    let mut r = Reader { text, at: 0 };
    let fault = |r: &Reader| Unread::Text { line: 1 + text.as_bytes()[..r.at].iter().filter(|b| **b == b'\n').count() };
    let mut all = r.file().ok_or_else(|| fault(&r))?;
    sort_by(&mut all, |a, b| a.id.cmp(&b.id));
    match all.windows(2).find(|w| w[0].id == w[1].id) {
        Some(w) => Err(Unread::Twice { id: w[0].id }),
        None => Ok(all),
    }
}

impl<'a> Reader<'a> {
    /// The next sign that is no space and in no remark; it stays the next.
    fn peek(&mut self) -> Option<u8> {
        loop {
            let rest = self.text.as_bytes().get(self.at..)?;
            if rest.starts_with(b"/*") {
                self.at += 2;
                self.at += self.text.get(self.at..)?.find("*/")? + 2;
            } else if rest.first()?.is_ascii_whitespace() {
                self.at += 1;
            } else {
                return rest.first().copied();
            }
        }
    }

    fn take(&mut self, sign: u8) -> Option<()> {
        (self.peek()? == sign).then(|| self.at += 1)
    }

    /// The signs from here on that `fits`, at least one.
    fn run(&mut self, fits: impl Fn(u8) -> bool) -> Option<&'a str> {
        self.peek()?;
        let rest = self.text.get(self.at..)?;
        let end = rest.bytes().position(|b| !fits(b)).unwrap_or(rest.len());
        self.at += end;
        rest.get(..end).filter(|s| !s.is_empty())
    }

    fn name(&mut self) -> Option<&'a str> {
        self.run(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    fn number(&mut self) -> Option<usize> {
        self.take(b'#')?;
        self.run(|b| b.is_ascii_digit())?.parse().ok()
    }

    fn file(&mut self) -> Option<Vec<Line<'a>>> {
        if self.name()? != "ISO-10303-21" {
            return None;
        }
        self.take(b';')?;
        // What stands before the lines says who wrote the file and by which version: nothing that changes how it is read.
        loop {
            if self.peek()?.is_ascii_alphabetic() {
                let name = self.name()?;
                if self.peek()? == b'(' {
                    self.values(0)?;
                }
                self.take(b';')?;
                if name == "DATA" {
                    break;
                }
            } else {
                return None;
            }
        }
        let mut all = vec![];
        while self.peek()? == b'#' {
            all.push(self.line()?);
        }
        (self.name()? == "ENDSEC").then_some(all)
    }

    fn line(&mut self) -> Option<Line<'a>> {
        let id = self.number()?;
        self.take(b'=')?;
        let mut parts = vec![];
        if self.peek()? == b'(' {
            self.take(b'(')?;
            while self.peek()? != b')' {
                parts.push((self.name()?, self.values(0)?));
            }
            self.take(b')')?;
        } else {
            parts.push((self.name()?, self.values(0)?));
        }
        self.take(b';')?;
        Some(Line { id, parts })
    }

    /// A list in brackets.
    fn values(&mut self, deep: usize) -> Option<Vec<Value<'a>>> {
        self.take(b'(')?;
        let mut all = vec![];
        if self.peek()? != b')' {
            all.push(self.value(deep)?);
            while self.peek()? == b',' {
                self.take(b',')?;
                all.push(self.value(deep)?);
            }
        }
        self.take(b')')?;
        Some(all)
    }

    fn value(&mut self, deep: usize) -> Option<Value<'a>> {
        if deep > DEEP {
            return None;
        }
        Some(match self.peek()? {
            b'#' => Value::Line(self.number()?),
            b'\'' => Value::Text(self.quoted()?),
            b'(' => Value::List(self.values(deep + 1)?),
            b'$' | b'*' => {
                self.at += 1;
                Value::Nothing
            }
            b'.' => {
                self.at += 1;
                let word = self.name()?;
                self.take(b'.')?;
                Value::Word(word)
            }
            b if b.is_ascii_alphabetic() => Value::Told(self.name()?, self.values(deep + 1)?),
            _ => {
                let digits = self.run(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'E' | b'e'))?;
                Value::Number(digits.parse().ok().filter(|x: &f64| x.is_finite())?)
            }
        })
    }

    /// A text between its marks; what is not plain ASCII stands there by its number.
    fn quoted(&mut self) -> Option<String> {
        self.take(b'\'')?;
        let mut out = String::new();
        loop {
            let rest = self.text.get(self.at..)?;
            let plain = rest.find(['\'', '\\'])?;
            out.push_str(rest.get(..plain)?);
            self.at += plain;
            let rest = rest.get(plain..)?;
            // How many signs it takes, and what each number has.
            let (len, wide) = if rest.starts_with("''") {
                out.push('\'');
                (2, 0)
            } else if rest.starts_with('\'') {
                self.at += 1;
                return Some(out);
            } else if rest.starts_with(r"\\") {
                out.push('\\');
                (2, 0)
            } else if rest.starts_with(r"\X2\") {
                (4, 4)
            } else if rest.starts_with(r"\X4\") {
                (4, 8)
            } else if rest.starts_with(r"\X\") {
                out.push(char::from(u8::from_str_radix(rest.get(3..5)?, 16).ok()?));
                (5, 0)
            } else if rest.starts_with(r"\S\") {
                out.push(char::from(rest.as_bytes().get(3).filter(|b| b.is_ascii())? + 128));
                (4, 0)
            } else if rest.starts_with(r"\P") {
                // Which alphabet the last kind is from: the first one is meant.
                (4, 0)
            } else {
                return None;
            };
            self.at += len;
            if wide > 0 {
                let coded = self.text.get(self.at..)?.split_once(r"\X0\")?.0;
                self.at += coded.len() + 4;
                out.push_str(&coded_text(coded, wide)?);
            }
        }
    }
}

/// Letters by their numbers, each this many digits long: two of four digits may make one letter.
fn coded_text(coded: &str, wide: usize) -> Option<String> {
    let numbers = coded.as_bytes().chunks(wide).map(|c| u32::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok());
    let numbers: Vec<u32> = numbers.collect::<Option<_>>()?;
    if wide == 8 {
        return numbers.into_iter().map(char::from_u32).collect();
    }
    let short: Vec<u16> = numbers.into_iter().map(|n| u16::try_from(n).ok()).collect::<Option<_>>()?;
    String::from_utf16(&short).ok()
}
