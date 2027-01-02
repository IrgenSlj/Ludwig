//! The values of a stroke ([`ludwig_ops::values`]) as the tool in hand has them (V627, V628): which it reads, what each is, and the
//! one way to set it. Typed (`size 2`, `opacity 45`, or the name and then the number), by a key or by a program, it ends here.

use super::Pad;
use super::line::Told;
use super::settings::digits;
use crate::tool::catalogue::{Control, Kind};
use crate::tool::talk::plain;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::measure::{Worked, worked_out};
use ludwig_book::pen::{Change, Opacity, Size};
use ludwig_ops::values::{OPACITY, SIZE, SMOOTHING, Unit, VALUES, Value, find};

/// A value as a window shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadView {
    pub of: &'static Value,
    pub now: f64,
    pub range: [f64; 2],
}

impl ToJson for ReadView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.of.id)
            .field("name", &self.of.name)
            .field("unit", &self.of.unit.sign())
            .field("now", &self.now)
            .field("range", &self.range);
    }
}

impl Pad {
    /// What the tool in hand reads, each as it is now.
    pub(super) fn values_view(&self) -> Vec<ReadView> {
        VALUES.iter().filter_map(|of| self.value(of)).collect()
    }

    /// One value of the tool in hand; none where it does not read it.
    fn value(&self, of: &'static Value) -> Option<ReadView> {
        let (mut style, kind) = (self.style(), self.entry.kind);
        let (now, range) = if *of == SIZE {
            // As far as the ladder goes, in mm as it lands on the paper.
            let is = *style.size(kind.sized(&style)?.0);
            let mm = |size: Size| (self.on_paper(self.drawn_px(size)) * 100.0).round() / 100.0;
            let [low, .., high] = Size::LADDER;
            (mm(is), [mm(low), mm(high)])
        } else if *of == OPACITY {
            let reads = kind.controls().contains(&Control::Opacity);
            (reads.then(|| (self.shown().pen.opacity.fraction() * 100.0).round())?, of.range?)
        } else if *of == SMOOTHING {
            ((kind == Kind::Freehand).then(|| f64::from(self.stabilization.unwrap_or(0)))?, of.range?)
        } else {
            return None;
        };
        Some(ReadView { of, now, range })
    }

    /// Sets a value and says what it is now, or why it cannot be that.
    pub(super) fn set_value(&mut self, of: &'static Value, n: f64) -> Told {
        let Some(ReadView { range: [low, high], .. }) = self.value(of) else {
            return Err(format!("{} has no {}.", self.entry.name, of.name.to_ascii_lowercase()));
        };
        if !(low..=high).contains(&n) {
            return Err(format!("{}: {} to {} {}.", of.name, digits(low), digits(high), of.unit.sign()));
        }
        if *of == SIZE {
            let mut style = self.style();
            if let Some((control, _)) = self.entry.kind.sized(&style) {
                *style.size(control) = self.size_for(n);
                self.wear(style);
            }
        } else if *of == OPACITY {
            if let Some(o) = Opacity::new(n / 100.0) {
                self.change(Change::Opacity(o));
            }
        } else if *of == SMOOTHING {
            self.stabilization = Some(n.round() as u32);
        }
        self.changed.chrome = true;
        Ok(self.value_said(of))
    }

    /// What the tool in hand draws with this size, screen px.
    fn drawn_px(&self, size: Size) -> f64 {
        let (mut style, kind) = (self.style(), self.entry.kind);
        let Some((control, _)) = kind.sized(&style) else { return 0.0 };
        *style.size(control) = size;
        kind.sized(&style).map_or(0.0, |(_, px)| px)
    }

    /// The size that draws nearest to so many mm on the paper. Letters grow by a rule of their own, so it is looked for, not reckoned.
    fn size_for(&self, mm: f64) -> Size {
        let off = |size: Size| self.measured(self.drawn_px(size)) - mm;
        let last = (Size::LADDER.len() - 1) as f64;
        let (mut low, mut high) = (0.0, last);
        for _ in 0..24 {
            let mid = f64::midpoint(low, high);
            if off(Size::at(mid)) < 0.0 { low = mid } else { high = mid }
        }
        let (a, b) = (Size::at(low), Size::at(high));
        if off(a).abs() < off(b).abs() { a } else { b }
    }

    fn value_said(&self, of: &'static Value) -> String {
        self.value(of).map(|v| format!("{} {} {}", of.name, digits(v.now), of.unit.sign())).unwrap_or_default()
    }

    /// A value typed for the tool in hand: `size 2`, `opacity=45 %`; its name alone asks for the number and says how it stands. None
    /// where the words name no value that the tool reads.
    pub(super) fn value_typed(&mut self, text: &str) -> Option<Told> {
        // No cut at an index and no letters but ASCII: either brings its tables into the page.
        let rest = text.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let name = text.strip_suffix(rest).unwrap_or_default();
        let (of, rest) = match self.line.asks.as_deref().and_then(find) {
            Some(of) if name.is_empty() => (of, text),
            _ => (find(&plain(name))?, rest.trim_start_matches([' ', '=', ':'])),
        };
        let now = self.value(of)?;
        if rest.is_empty() {
            self.line.asks = Some(of.id.into());
            let [low, high] = now.range.map(digits);
            return Some(Ok(format!("{}: {low} to {high}. {}.", self.value_said(of), of.about)));
        }
        let number = if of.unit == Unit::Percent { rest.trim_end_matches(['%', ' ']) } else { rest };
        let Worked { n, length } = worked_out(number)?;
        if length && of.unit != Unit::Mm {
            return Some(Err(format!("{}: a number without a unit.", of.name)));
        }
        let told = self.set_value(of, n);
        if told.is_ok() {
            self.line.asks = None;
        }
        Some(told)
    }
}
