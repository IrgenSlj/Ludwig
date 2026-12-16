//! Hatch patterns as families of parallel lines, and their text format.
//!
//! The text format is the one most drafting programs read:
//!
//! ```text
//! ;%UNITS=MM
//! *NAME,Description
//! ;%TYPE=DRAFTING
//! angle, x-origin, y-origin, shift, pitch [, dash, dash, ...]
//! ```
//!
//! Each family line draws lines at `angle` degrees through the origin, repeated every `pitch` across the lines and
//! moved `shift` along them on each repeat. A dash is drawn when positive, skipped when negative, and a dot when
//! zero; no dashes draws solid lines. A pattern with no families is a solid fill. `;` starts a comment. Two comment
//! directives give the units (`;%UNITS=MM` or `INCH`, kept until changed) and the space (`;%TYPE=DRAFTING`, measured
//! on paper and scaled with the drawing, or `MODEL`, measured on the building). A `TYPE` line applies to the open
//! pattern while it has no family yet, otherwise to the next one.

use ludwig_math::angle::direction;
use ludwig_math::vec::{Dir2, Vec2};

/// What one pattern unit is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Mm,
    Inch,
}

impl Units {
    pub fn mm(self) -> f64 {
        match self {
            Units::Mm => 1.0,
            Units::Inch => 25.4,
        }
    }
    fn tag(self) -> &'static str {
        match self {
            Units::Mm => "MM",
            Units::Inch => "INCH",
        }
    }
}

/// Where a pattern is measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// On paper: spacing stays the same on every printed scale.
    #[default]
    Drafting,
    /// On the building: spacing scales with the drawing (brick courses, tiles, boards).
    Model,
}

impl Space {
    fn tag(self) -> &'static str {
        match self {
            Space::Drafting => "DRAFTING",
            Space::Model => "MODEL",
        }
    }
}

/// Parallel lines at one angle. Lengths are pattern units.
#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    /// Degrees counter-clockwise from +x (y up).
    pub angle_deg: f64,
    /// Where line zero passes, from the pattern origin.
    pub origin: Vec2,
    /// How far each repeat moves along the line.
    pub shift: f64,
    /// Distance between neighbouring lines, across them; never zero.
    pub pitch: f64,
    /// Positive draws, negative skips, zero is a dot. Empty draws solid lines.
    pub dashes: Vec<f64>,
}

impl Family {
    pub fn line(angle_deg: f64, pitch: f64) -> Family {
        Family { angle_deg, origin: Vec2::ZERO, shift: 0.0, pitch, dashes: Vec::new() }
    }
    /// The direction along the lines; `None` for an angle that is not finite.
    pub fn dir(&self) -> Option<Dir2> {
        direction(self.angle_deg)
    }
    /// The length of one dash period; zero for solid lines.
    pub fn period(&self) -> f64 {
        self.dashes.iter().map(|d| d.abs()).sum()
    }
    /// Why the family cannot be drawn: a number that is not finite, no pitch, or a dash pattern of no length.
    pub fn check(&self) -> Result<(), &'static str> {
        let finite = [self.angle_deg, self.origin.x, self.origin.y, self.shift, self.pitch]
            .iter()
            .chain(&self.dashes)
            .all(|v| v.is_finite());
        if !finite {
            return Err("numbers must be finite");
        }
        if self.pitch == 0.0 {
            return Err("the pitch between lines must not be zero");
        }
        if !self.dashes.is_empty() && self.period() == 0.0 {
            return Err("a dash pattern must have a length");
        }
        Ok(())
    }
}

/// A named hatch pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// Letters, digits, `-` and `_`.
    pub name: String,
    pub description: String,
    pub units: Units,
    pub space: Space,
    /// Empty for a solid fill.
    pub families: Vec<Family>,
}

impl Pattern {
    pub fn is_solid(&self) -> bool {
        self.families.is_empty()
    }
    pub fn check(&self) -> Result<(), &'static str> {
        let name_ok =
            !self.name.is_empty() && self.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !name_ok {
            return Err("a pattern name is letters, digits, '-' and '_'");
        }
        if self.description.contains(['\n', '\r', ';']) {
            return Err("a description is one line without ';'");
        }
        self.families.iter().try_for_each(Family::check)
    }
}

/// Why a pattern file was refused.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    /// 1-based.
    pub line: usize,
    pub why: &'static str,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.why)
    }
}

impl std::error::Error for ParseError {}

fn directive<'a>(comment: &'a str, key: &str) -> Option<&'a str> {
    let rest = comment.trim().strip_prefix('%')?.trim_start();
    let (k, v) = rest.split_once('=')?;
    k.trim().eq_ignore_ascii_case(key).then(|| v.trim())
}

/// Reads every pattern in a file.
pub fn parse(text: &str) -> Result<Vec<Pattern>, ParseError> {
    let mut out: Vec<Pattern> = Vec::new();
    let mut units = Units::Mm;
    let mut next_space = Space::Drafting;
    for (i, raw) in text.lines().enumerate() {
        let err = |why| ParseError { line: i + 1, why };
        let (body, comment) = match raw.split_once(';') {
            Some((b, c)) => (b.trim(), Some(c)),
            None => (raw.trim(), None),
        };
        if let Some(c) = comment {
            if let Some(v) = directive(c, "UNITS") {
                units = match v.to_ascii_uppercase().as_str() {
                    "MM" => Units::Mm,
                    "INCH" | "INCHES" => Units::Inch,
                    _ => return Err(err("units are MM or INCH")),
                };
            }
            if let Some(v) = directive(c, "TYPE") {
                let space = match v.to_ascii_uppercase().as_str() {
                    "DRAFTING" => Space::Drafting,
                    "MODEL" => Space::Model,
                    _ => return Err(err("type is DRAFTING or MODEL")),
                };
                match out.last_mut() {
                    Some(p) if p.families.is_empty() && body.is_empty() => p.space = space,
                    _ => next_space = space,
                }
            }
        }
        if body.is_empty() {
            continue;
        }
        if let Some(head) = body.strip_prefix('*') {
            let (name, description) = head.split_once(',').unwrap_or((head, ""));
            let p = Pattern {
                name: name.trim().to_owned(),
                description: description.trim().to_owned(),
                units,
                space: std::mem::take(&mut next_space),
                families: Vec::new(),
            };
            p.check().map_err(err)?;
            out.push(p);
            continue;
        }
        let Some(p) = out.last_mut() else { return Err(err("a family line before any *NAME line")) };
        let nums: Vec<f64> = body
            .split(',')
            .map(|s| s.trim().parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| err("a family line is numbers separated by commas"))?;
        let [angle_deg, x, y, shift, pitch, dashes @ ..] = nums.as_slice() else {
            return Err(err("a family line needs angle, origin x, origin y, shift and pitch"));
        };
        let f = Family {
            angle_deg: *angle_deg,
            origin: Vec2::new(*x, *y),
            shift: *shift,
            pitch: *pitch,
            dashes: dashes.to_vec(),
        };
        f.check().map_err(err)?;
        p.families.push(f);
    }
    Ok(out)
}

/// Writes patterns so [`parse`] reads them back equal. Each pattern names its units and space.
pub fn write(patterns: &[Pattern]) -> String {
    let mut s = String::new();
    for p in patterns {
        s += &format!(";%UNITS={}\n*{},{}\n;%TYPE={}\n", p.units.tag(), p.name, p.description, p.space.tag());
        for f in &p.families {
            s += &format!("{}, {},{}, {},{}", f.angle_deg, f.origin.x, f.origin.y, f.shift, f.pitch);
            for d in &f.dashes {
                s += &format!(", {d}");
            }
            s.push('\n');
        }
    }
    // Some readers need a blank line after the last pattern.
    s.push('\n');
    s
}
