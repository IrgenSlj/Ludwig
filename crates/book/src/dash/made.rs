//! Line types made by hand (V282): a few pieces in turn, each a line, a dot or a gap, each as strong as one likes.
//!
//! Every strength is painted as a line of its own over the same way: its pattern has the other strengths' pieces as gaps and
//! begins with its first piece, so its way begins there too. No painter and no file needs a word for strengths, then.

use super::{LONGEST, Step};
use crate::json;
use crate::paint::Rgba;
use crate::pen::Dash;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::parts::{Spot, cut};
use ludwig_plane::path::{Path, Span};

/// The most pieces a line type has.
pub const MOST: usize = 8;
/// The least a piece shows, in percent; what shows less is a gap.
const LEAST: u8 = 10;

/// A piece `long` hundredths of the line's width, 0 for a dot, `strong` percent; one of no strength is a gap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Bit {
    long: u16,
    strong: u8,
}

/// A line type made by hand; [`Made::read`] makes it. The first piece is drawn, and the last joins no equal one to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Made {
    bits: [Bit; MOST],
    count: u8,
}

/// What is painted of a line type at one strength: `dash` from `lead` on, both in line widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub strong: u8,
    pub lead: f64,
    pub dash: Dash,
}

impl Made {
    const EMPTY: Self = Self { bits: [Bit { long: 0, strong: 0 }; MOST], count: 0 };

    /// Reads the words after `made`: how long each piece is, in line widths, 0 for a dot and below zero for a gap, and after
    /// an `@` how strong it is, in percent.
    pub(super) fn read<'a>(words: impl Iterator<Item = &'a str>) -> Result<Dash, &'static str> {
        const FORM: &str = "a line type made by hand has up to 8 pieces in line widths, a gap below zero and a dot 0, each with \
                            its strength in percent if it is less than 100: made 10 -3 0 -3 6@40 -3";
        let mut made = Self::EMPTY;
        for word in words {
            let (long, strong) = word.split_once('@').map_or((word, None), |(l, s)| (l, Some(s)));
            let long = json::from_str::<f64>(long).map_err(|_| FORM)?;
            let strong = strong.map_or(Ok(100), |s| s.parse::<u8>().map_err(|_| FORM))?;
            let hundredths = (long.abs() * 100.0).round();
            if !(0.0..=LONGEST).contains(&hundredths) || !(LEAST..=100).contains(&strong) {
                return Err("a piece is at most 500 line widths long, and shows 10 to 100 percent");
            }
            let bit = Bit { long: hundredths as u16, strong: if long < 0.0 { 0 } else { strong } };
            made.push(bit).ok_or(FORM)?;
        }
        made.checked()
    }

    fn bits(&self) -> &[Bit] {
        self.bits.get(..usize::from(self.count)).unwrap_or_default()
    }

    /// Puts a piece at the end; one as strong as the last makes that longer.
    fn push(&mut self, bit: Bit) -> Option<()> {
        let count = usize::from(self.count);
        if let Some(last) = count.checked_sub(1).and_then(|i| self.bits.get_mut(i)).filter(|l| l.strong == bit.strong) {
            last.long = last.long.saturating_add(bit.long);
            return Some(());
        }
        *self.bits.get_mut(count)? = bit;
        self.count += 1;
        Some(())
    }

    fn checked(mut self) -> Result<Dash, &'static str> {
        let (Some(first), Some(last)) = (self.bits().first().copied(), self.bits().last().copied()) else {
            return Err("a line type has pieces");
        };
        if first.strong == 0 {
            return Err("a line type begins with a line or a dot");
        }
        if self.count > 1 && first.strong == last.strong {
            self.count -= 1;
            self.bits[0].long = first.long.saturating_add(last.long);
            self.bits[usize::from(self.count)] = Bit::default();
        }
        if self.count < 2 {
            return Err("a line type has a gap, or pieces of two strengths");
        }
        // The ends are round: a gap no longer than the line is wide closes.
        if self.bits().iter().any(|b| b.strong == 0 && b.long <= 100) {
            return Err("a gap is longer than the line is wide");
        }
        Ok(self.usual().unwrap_or(Dash::Made(self)))
    }

    /// The dash this is where it is one of the four kinds at its full strength.
    fn usual(&self) -> Option<Dash> {
        let width = |long: u16| f64::from(long) / 100.0;
        let (kind, line, gap) = match *self.bits() {
            [Bit { long: 0, strong: 100 }, Bit { long: gap, strong: 0 }] => (Dash::Dotted, 0, gap),
            [Bit { long, strong: 100 }, Bit { long: gap, strong: 0 }] => (Dash::Dashed, long, gap),
            [
                Bit { long, strong: 100 },
                Bit { long: gap, strong: 0 },
                Bit { long: 0, strong: 100 },
                Bit { long: other, strong: 0 },
            ] if gap == other && long > 0 => (Dash::DashDot, long, gap),
            _ => return None,
        };
        kind.with([width(line), width(gap)]).ok()
    }

    pub(super) fn said(&self) -> String {
        let mut said = String::from("made");
        for b in self.bits() {
            said.push_str(if b.strong == 0 { " -" } else { " " });
            super::say(&mut said, f64::from(b.long) / 100.0);
            if !matches!(b.strong, 0 | 100) {
                said.push('@');
                super::say(&mut said, f64::from(b.strong));
            }
        }
        said
    }

    /// The pieces and gaps in turn, whatever their strengths; none where no gap is.
    pub(super) fn steps(&self) -> Vec<Step> {
        let mut whole = Self::EMPTY;
        for b in self.bits() {
            whole.push(Bit { long: b.long, strong: if b.strong > 0 { 100 } else { 0 } });
        }
        let step = |b: &Bit| match (b.strong, f64::from(b.long) / 100.0) {
            (0, l) => Step::Off(l),
            (_, 0.0) => Step::Dot,
            (_, l) => Step::On(l),
        };
        if whole.count < 2 { Vec::new() } else { whole.bits().iter().map(step).collect() }
    }

    /// The faint ones first, so that a strong one lies over their round ends.
    fn layers(&self) -> Vec<Layer> {
        let mut out: Vec<Layer> = Vec::new();
        for strong in (1..=100).filter(|&s| self.bits().iter().any(|b| b.strong == s)) {
            // Its first piece: none before it is as strong, and the last of all is not where the first is.
            let first = self.bits().iter().take_while(|b| b.strong != strong).count();
            let (before, from) = self.bits().split_at(first);
            let mut own = Self::EMPTY;
            for b in from.iter().chain(before) {
                let strong = if b.strong == strong { 100 } else { 0 };
                own.push(Bit { long: b.long, strong });
            }
            let lead = before.iter().map(|b| f64::from(b.long)).sum::<f64>() / 100.0;
            out.push(Layer { strong, lead, dash: Dash::Made(own) });
        }
        out
    }
}

impl Dash {
    /// The one with these pieces and gaps in turn, in hundredths of the line's width.
    pub(crate) fn pieced(all: impl Iterator<Item = Option<u16>>) -> Option<Self> {
        let mut made = Made::EMPTY;
        for (i, long) in all.enumerate() {
            made.push(Bit { long: long?, strong: if i % 2 == 0 { 100 } else { 0 } })?;
        }
        made.checked().ok()
    }

    /// What is painted of it, one for each strength.
    pub fn layers(self) -> Vec<Layer> {
        match self {
            Dash::Made(made) => made.layers(),
            dash => vec![Layer { strong: 100, lead: 0.0, dash }],
        }
    }
}

impl Layer {
    /// `ink` as strong as this layer is.
    pub fn ink(&self, Rgba(ink): Rgba) -> Rgba {
        Rgba((ink & !0xff) | ((ink & 0xff) * u32::from(self.strong) / 100))
    }

    /// The way this layer is painted on, `width` wide: `path` from where its pattern begins; `None` where it ends before.
    pub fn way(&self, path: &Path, width: f64) -> Option<Path> {
        let mut lead = self.lead * width;
        if lead <= Tol::RESOLUTION.mm() {
            return Some(path.clone());
        }
        let at = path.curves().iter().enumerate().find_map(|(span, c)| {
            let long = c.length();
            let here = (lead < long).then(|| Spot { span, t: c.onward(0.0, lead) });
            lead -= long;
            here
        })?;
        // A circle by its two halves, which have ends.
        let open = Path::new(path.start(), &path.spans().collect::<Vec<_>>(), Tol::RESOLUTION).ok()?;
        let parts = cut(&open, &[at], Tol::RESOLUTION).ok()?;
        let rest: Vec<Curve> = parts.pieces.get(*parts.at.first()?..)?.iter().map(|p| p.curve).collect();
        let start = rest.first()?.ends()?.0;
        Path::new(start, &rest.iter().map(Span::of).collect::<Vec<_>>(), Tol::RESOLUTION).ok()
    }
}
