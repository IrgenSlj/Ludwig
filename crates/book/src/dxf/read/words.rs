//! The words of a file as labels in our lettering: a line of text, and a paragraph (MTEXT, D2h), which comes in as one
//! label to a line, so that each stands where the file has it, in the middle and at the right too.

use super::{DAMAGED, Entity, FAR, Record, Why, count, number, point, turned};
use crate::keyed::Keyed;
use crate::model::{BASELINE, Body, CAPITAL, Note, Place};
use crate::{Point2, Vec2};
use ludwig_math::tol::RESOLUTION;
use ludwig_plane::letter;

pub(super) const EMPTY: Why = " that is empty";
const LONG: Why = " that is too long";

/// A line's width lettered `height` high, or a note's estimate where the lettering lacks a letter.
fn wide(text: &str, height: f64) -> f64 {
    letter::width(text, height).unwrap_or(text.chars().count() as f64 * 0.56 * height / CAPITAL)
}

impl Entity<'_> {
    /// A line of text as a label, its base line where the file has it.
    pub(super) fn label(&self) -> Result<(Body, Place), Why> {
        let r = self.r;
        let map = self.plane()?;
        let text = decoded(r.text(1).unwrap_or_default());
        let text = text.trim_end();
        if text.trim_start().is_empty() {
            return Err(EMPTY);
        }
        if text.len() > crate::edit::MAX_NOTE {
            return Err(LONG);
        }
        let height = r.real(40).map(|h| h * map.height()).filter(|h| *h > RESOLUTION).ok_or(DAMAGED)?;
        // Where it stands: by its left end on the base line, or as it says, by its second point.
        // An attribute has its height above the line elsewhere than a text.
        let (across, up) = (r.int(72), r.int(if r.kind() == "TEXT" { 73 } else { 74 }));
        let placed = (across, up) != (0, 0) && !matches!(across, 3 | 5) && r.text(11).is_some();
        let at = point(r, if placed { 11 } else { 10 }, &map)?;
        let back = match across {
            1 | 4 if placed => wide(text, height) / 2.0,
            2 if placed => wide(text, height),
            _ => 0.0,
        };
        let rise = match up {
            _ if placed && across == 4 => -height / 2.0,
            1 if placed => height / CAPITAL - height,
            2 if placed => -height / 2.0,
            3 if placed => -height,
            _ => 0.0,
        };
        let along = map.dir(turned(r.real(50).unwrap_or(0.0)));
        Ok(standing(text, height, at, along, map.mirrors(), Vec2::new(-back, rise)))
    }

    /// A paragraph as a label to each of its lines. What it says of fonts and colours is dropped, as a text's style is.
    pub(super) fn paragraph(&self, changed: &mut Keyed<String, usize>) -> Result<Vec<(Body, Place)>, Why> {
        // Newer files say it all a second time after this mark, in an order of its own.
        let end = self.r.0.iter().position(|g| g.0 == 101).unwrap_or(self.r.0.len());
        let r = &Record(&self.r.0[..end]);
        let mirrored = self.plane()?.mirrors();
        let size = r.real(40).filter(|h| *h > 0.0).ok_or(DAMAGED)?;
        let all: String = r.0.iter().filter(|g| matches!(g.0, 1 | 3)).map(|g| g.1).collect();
        let (lines, mixed) = lines(&all, size);
        if lines.iter().all(|l| l.text.trim().is_empty()) {
            return Err(EMPTY);
        }
        if lines.iter().any(|l| l.text.len() > crate::edit::MAX_NOTE) {
            return Err(LONG);
        }
        // Its direction is the model's, or an angle in its own plane: the one written last holds.
        let along = match r.0.iter().rfind(|g| matches!(g.0, 11 | 50)) {
            Some((11, _)) => self.map.dir(r.at(11).ok_or(DAMAGED)?.to_vec()),
            _ => self.plane()?.dir(turned(r.real(50).unwrap_or(0.0))),
        };
        if !(along.length().is_finite() && along.length() > 0.0) {
            return Err(DAMAGED);
        }
        let at = point(r, 10, &self.map)?;
        let tall = self.map.height();
        if !lines.iter().all(|l| l.height * tall > RESOLUTION) {
            return Err(DAMAGED);
        }

        // From one base line to the next: five parts to a height of three, times the paragraph's own factor.
        let pitch = |l: &Line| l.height * tall * 5.0 / 3.0 * r.real(44).filter(|f| *f > 0.0).unwrap_or(1.0);
        let column = r.real(41).unwrap_or(0.0) * self.map.scale;
        // A file may say how high its text came out. Where the lines it breaks itself fill that, they all fitted, though
        // our letters may be wider than its font's.
        let filled = r.real(43).is_some_and(|h| h * tall < lines.iter().map(pitch).sum::<f64>());
        let count_before = lines.len();
        let lines: Vec<Line> = if column > 0.0 && !filled {
            lines.into_iter().flat_map(|l| l.within(column, tall)).collect()
        } else {
            lines
        };
        if lines.len() > count_before {
            count(changed, r, " broken into lines anew, by the width of our letters");
        }
        if mixed {
            count(changed, r, " with several heights in a line, set in the first");
        }

        let widths: Vec<f64> = lines.iter().map(|l| wide(&l.text, l.height * tall)).collect();
        let widest = widths.iter().copied().fold(0.0, f64::max);
        let column = if column > 0.0 { column } else { widest };
        let corner = (r.int(71).clamp(1, 9) - 1) as u8;
        let side = [Side::Left, Side::Middle, Side::Right][usize::from(corner % 3)];
        let deep = lines[0].height * tall + lines.iter().skip(1).map(pitch).sum::<f64>();
        let mut base = [0.0, deep / 2.0, deep][usize::from(corner / 3)] - lines[0].height * tall;
        let mut out = Vec::new();
        for (i, (line, width)) in lines.iter().zip(&widths).enumerate() {
            if i > 0 {
                base -= pitch(line);
            }
            if !line.text.is_empty() {
                let from = line.side.unwrap_or(side).of(column - width) - side.of(column);
                out.push(standing(&line.text, line.height * tall, at, along, mirrored, Vec2::new(from, base)));
            }
        }
        if out.iter().any(|(body, _)| matches!(body, Body::Note(n) if !(n.at.x.is_finite() && n.at.y.is_finite()))) {
            return Err(FAR);
        }
        Ok(out)
    }
}

/// `text` as a label `height` high whose base line starts at `from`, measured from `at` along `along` and up from it.
/// In a mirror its letters would run backwards from the other end: they fill the same place, the right way round.
fn standing(text: &str, height: f64, at: Point2, along: Vec2, mirrored: bool, from: Vec2) -> (Body, Place) {
    let em = height / CAPITAL;
    let along = along * ((if mirrored { -1.0 } else { 1.0 }) / along.length());
    let start = if mirrored { -from.x - wide(text, height) } else { from.x };
    let margin = Note::margin(None) * em;
    let corner = Vec2::new(start - margin, from.y + BASELINE * em + margin);
    let note = |at| match letter::width(text, height) {
        Ok(_) => Note::label(text.to_owned(), at, em),
        Err(_) => Note::sized(text.to_owned(), at, em, None, None),
    };
    if along == Vec2::new(1.0, 0.0) {
        return (Body::Note(note(at + corner)), Place::IDENTITY);
    }
    (Body::Note(note(Point2::ORIGIN + corner)), Place { a: along.x, b: along.y, t: at.to_vec() })
}

/// Which side of its column a line keeps to.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Middle,
    Right,
}

impl Side {
    /// How much of `room` lies before it.
    fn of(self, room: f64) -> f64 {
        match self {
            Side::Left => 0.0,
            Side::Middle => room / 2.0,
            Side::Right => room,
        }
    }
}

/// A line of a paragraph, its height in the file's units.
struct Line {
    text: String,
    height: f64,
    /// Where the paragraph says so itself.
    side: Option<Side>,
}

impl Line {
    /// The line broken between its words so that each part is at most `column` wide; a longer word stays whole.
    fn within(self, column: f64, tall: f64) -> Vec<Line> {
        let mut parts: Vec<String> = Vec::new();
        for word in self.text.split(' ') {
            let longer = parts.last().map(|last| [last, word].join(" "));
            let fits = |longer: &String| longer.trim_start() == word || wide(longer, self.height * tall) <= column;
            match (longer.filter(fits), parts.last_mut()) {
                (Some(longer), Some(last)) => *last = longer,
                _ => parts.push(word.to_owned()),
            }
        }
        parts.into_iter().map(|text| Line { text, ..self }).collect()
    }
}

/// A paragraph's lines without the format's codes, and whether one of them has letters of several heights. `size` is
/// its height; `\H` sets another, up to the end of its braces.
fn lines(text: &str, size: f64) -> (Vec<Line>, bool) {
    let blank = |height, side| Line { text: String::new(), height, side };
    let (mut out, mut mixed) = (vec![blank(size, None)], false);
    let (mut height, mut outer, mut side) = (size, Vec::new(), None);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let code = if c == '\\' { rest.as_bytes().get(1).copied().unwrap_or_default() } else { 0 };
        // A code with a value runs to its semicolon; without one it says nothing.
        let valued = b"HpSfFCcWQTA".contains(&code);
        // Only a recognised pair of ASCII bytes consumes both bytes. A literal may be multibyte.
        let tail = rest.get(2..).unwrap_or_default();
        let (value, after) = if valued { tail.split_once(';').unwrap_or(("", tail)) } else { ("", "") };
        let mut said = String::new();
        let mut ends = false;
        rest = match code {
            b'P' | b'N' | b'X' => {
                ends = true;
                tail
            }
            b'~' => {
                said.push(' ');
                tail
            }
            b'\\' | b'{' | b'}' => {
                said.push(char::from(code));
                tail
            }
            b'L' | b'l' | b'O' | b'o' | b'K' | b'k' => tail,
            b'H' => {
                let (times, by) = value.strip_suffix('x').map_or((1.0, value), |by| (height, by));
                height = number(by).map(|h| h * times).filter(|h| *h > 0.0).unwrap_or(height);
                after
            }
            b'p' => {
                side = match value.split_once('q').and_then(|v| v.1.chars().next()) {
                    Some('l' | 'j' | 'd') => Some(Side::Left),
                    Some('c') => Some(Side::Middle),
                    Some('r') => Some(Side::Right),
                    _ => side,
                };
                after
            }
            b'S' => {
                said = stacked(value);
                after
            }
            _ if valued => after,
            _ if c == '{' => {
                outer.push(height);
                rest.get(1..).unwrap_or_default()
            }
            _ if c == '}' => {
                height = outer.pop().unwrap_or(height);
                rest.get(1..).unwrap_or_default()
            }
            _ if rest.starts_with("^J") => {
                ends = true;
                tail
            }
            _ => {
                let (kept, taken) = sign(rest, c);
                said.extend(kept);
                rest.get(taken..).unwrap_or_default()
            }
        };
        let last = out.len() - 1;
        let line = &mut out[last];
        if line.text.is_empty() {
            (line.height, line.side) = (height, side);
        } else if !said.trim().is_empty() {
            mixed |= line.height != height;
        }
        line.text += &said;
        if ends {
            out.push(blank(height, side));
        }
    }
    for line in &mut out {
        line.text.truncate(line.text.trim_end().len());
    }
    (out, mixed)
}

/// Two short texts one over the other, as one after a slash; a tolerance may leave one of them out.
fn stacked(value: &str) -> String {
    let (over, under) = value.split_once(['^', '/', '#']).unwrap_or((value, ""));
    let (over, under) = (decoded(over), decoded(under));
    let (over, under) = (over.trim(), under.trim());
    if over.is_empty() || under.is_empty() { [over, under].concat() } else { [over, under].join("/") }
}

/// A line of text without the format's codes.
fn decoded(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let (kept, taken) = sign(rest, c);
        out.extend(kept);
        rest = rest.get(taken..).unwrap_or_default();
    }
    out
}

/// The character that `rest`, which begins with `c`, says first, and the bytes it takes: `%%c` is Ø, `%%d` °, `%%p` ±,
/// `%%%` a percent sign, `%%u` and `%%o` lines under and over it, which are dropped; `\U+` and four digits a character;
/// `^` a control character.
fn sign(rest: &str, c: char) -> (Option<char>, usize) {
    let hex = |t: &str| t.get(3..7).and_then(|h| u32::from_str_radix(h, 16).ok());
    let next = |n: usize| rest.as_bytes().get(n).copied().unwrap_or_default();
    match c {
        '%' if next(1) == b'%' => match next(2).to_ascii_lowercase() {
            b'c' => (Some('Ø'), 3),
            b'd' => (Some('°'), 3),
            b'p' => (Some('±'), 3),
            b'%' => (Some('%'), 3),
            b'u' | b'o' | b'k' => (None, 3),
            _ => (Some('%'), 1),
        },
        '\\' if matches!(next(1), b'U' | b'u') && next(2) == b'+' => match hex(rest) {
            Some(n) => (char::from_u32(n).or(Some('\u{fffd}')), 7),
            None => (Some(c), 1),
        },
        '^' if next(1) == b' ' => (Some('^'), 2),
        '^' if next(1).is_ascii_uppercase() => (Some(' '), 2),
        c if c.is_control() => (None, c.len_utf8()),
        c => (Some(c), c.len_utf8()),
    }
}
