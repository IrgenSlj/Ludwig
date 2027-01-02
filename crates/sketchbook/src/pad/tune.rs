//! The size a wheel turns ([`Pad::wheeled`], C3), and size and opacity by Alt + drag on the paper (C2), the painter's gesture of
//! the common design editors. The press keeps its place and shows what the tool in hand draws there at its size; right makes it
//! larger, ten times finer with Shift, down more opaque. A drag changes one value, the one its first clear movement points to;
//! a diagonal changes neither. The whole drag is one change of the pad's style (and, with a selection, one restyle of it); Esc
//! puts the values back. The right button does it too, and Control beside Alt, as painters' hands know it (V624). An Alt click that does
//! not move takes the colour of what lies under it. On the press Shift stays the quick rule's key and Alt is free in every tool that reads a size; only
//! select reads Alt, to copy, and select reads no size.

use super::Pad;
use crate::gesture::{Button, Phase, PointerInput};
use crate::tool::catalogue::Control;
use crate::tool::{Draft, Style, circle_guide};
use crate::{Point2, Vec2};
use ludwig_book::layer::{LayerDef, Own};
use ludwig_book::paint::{self, Geom, Part};
use ludwig_book::pen::{Change, Opacity, Pen, Size};
use ludwig_book::view::CSS_PX_PER_MM;

/// A size turned this near to one worth finding again, in ladder stops, rests on it.
const REST: f64 = 0.1;
/// How much of its travel a size turned finely takes.
const FINE: f64 = 0.1;

/// Screen px a drag moves before it takes a value.
const DECIDE_PX: f64 = 6.0;
/// Screen px right per ladder stop (a quarter octave), each size between two stops on the way: the 28 stops take 672 px.
const STOP_PX: f64 = 24.0;
/// Opacity per screen px down: from the faintest to full in 360 px.
const OPACITY_PER_PX: f64 = 1.0 / 400.0;
/// The readout's letters, screen px.
const READOUT_PX: f64 = 12.0;

/// The value a drag changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Size,
    Opacity,
}

/// A drag under way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tune {
    id: u32,
    /// The press, screen px.
    from: Point2,
    /// The style at the press, and as it was kept, which Esc puts back.
    start: Style,
    kept: (Style, Own, Option<Pen>),
    axis: Option<Axis>,
    /// Where the size stands on its ladder, and the pointer's x that brought it there.
    place: f64,
    x: f64,
    /// A press of the first button, which as a click takes a colour.
    first: bool,
    /// Esc ended it: the rest of the contact is kept from the tool and changes nothing.
    spent: bool,
}

impl Pad {
    /// What each stop of the ladder draws with the tool in hand, screen px.
    pub(super) fn widths(&self, control: Control, mut style: Style) -> Vec<f64> {
        let mut px = |size| {
            *style.size(control) = size;
            self.entry.kind.sized(&style).map_or(0.0, |(_, px)| px)
        };
        Size::LADDER.iter().map(|&size| px(size)).collect()
    }

    /// `style` with the size of the tool in hand at a place on its ladder. Unless it is turned finely it rests on the sizes worth
    /// finding again: the layer's own weight and those of drawing practice where it draws to scale, else the ladder's stops.
    pub(super) fn wheeled(&self, mut style: Style, to: f64, fine: bool) -> Style {
        let Some((control, _)) = self.entry.kind.sized(&style) else { return style };
        let near = |place: &f64| (place - to).abs() < REST;
        let rest = if fine {
            None
        } else if self.to_scale() {
            let widths = self.widths(control, style);
            let place = |weight: &u32| {
                let px = f64::from(*weight) / 100.0 * CSS_PX_PER_MM;
                let above = widths.partition_point(|w| *w <= px);
                let (a, b) = (widths.get(above.wrapping_sub(1))?, widths.get(above)?);
                Some((above - 1) as f64 + (px - a) / (b - a))
            };
            let own = self.look_in_hand().map(|(_, weight)| weight);
            own.iter().chain(&LayerDef::WEIGHTS).filter_map(place).find(near)
        } else {
            Some(to.round()).filter(near)
        };
        *style.size(control) = Size::at(rest.unwrap_or(to));
        style
    }

    /// Takes an Alt press on the paper, with the contact it begins, from the tool while the tool in hand reads a
    /// size. While a drag is under way every pointer's input is its own.
    pub(super) fn tune_input(&mut self, e: &PointerInput) -> bool {
        let Some(t) = self.tune else {
            let take = e.phase == Phase::Down
                && e.mods.alt
                && matches!(e.button, Button::Primary | Button::Secondary)
                && self.recognizer.idle()
                && !self.tool.busy()
                && self.entry.kind.sized(&self.style).is_some();
            if take {
                let mut start = self.style();
                let place = self.entry.kind.sized(&start).map_or(0.0, |(control, _)| start.size(control).place());
                self.tune = Some(Tune {
                    id: e.id,
                    from: e.at,
                    start,
                    kept: (self.style, self.own_in_hand(), self.apart),
                    axis: None,
                    place,
                    x: e.at.x,
                    first: e.button == Button::Primary,
                    spent: false,
                });
                self.show_tune(e.at);
            }
            return take;
        };
        match e.phase {
            _ if e.id != t.id || t.spent && e.phase == Phase::Move => {}
            Phase::Move => self.tune_to(t, e.at, e.mods.shift),
            Phase::Up => {
                self.tune_end(true);
                let clicked = t.axis.is_none() && t.from.distance(e.at) <= e.pointer.slop_px();
                if clicked && t.first && self.painter.on && self.entry.kind.controls().contains(&Control::Colour) {
                    self.colour_under(e.at);
                }
            }
            Phase::Cancel => self.tune_end(false),
            Phase::Down => {}
        }
        if t.spent && e.id == t.id && matches!(e.phase, Phase::Up | Phase::Cancel) {
            self.tune = None;
        }
        true
    }

    /// Esc during a drag: the values it began with come back. Whether there was one.
    pub(super) fn tune_restore(&mut self) -> bool {
        let Some(t) = self.tune.filter(|t| !t.spent) else { return false };
        self.tune_end(false);
        self.tune = Some(Tune { spent: true, ..t });
        true
    }

    fn tune_to(&mut self, mut t: Tune, at: Point2, fine: bool) {
        let d = at - t.from;
        if t.axis.is_none() && d.length() >= DECIDE_PX {
            let opacity = self.entry.kind.controls().contains(&Control::Opacity);
            t.axis = if d.x.abs() >= 2.0 * d.y.abs() {
                Some(Axis::Size)
            } else if opacity && d.y.abs() > 3.0 * d.x.abs() {
                Some(Axis::Opacity)
            } else {
                None
            };
        }
        let mut style = t.start;
        match t.axis {
            Some(Axis::Size) => {
                let by = (at.x - t.x) / STOP_PX * if fine { FINE } else { 1.0 };
                t.place = (t.place + by).max(0.0).min((Size::LADDER.len() - 1) as f64);
                t.x = at.x;
                style = self.wheeled(style, t.place, fine);
            }
            Some(Axis::Opacity) => {
                let f = (t.start.pen.opacity.fraction() + d.y * OPACITY_PER_PX).clamp(0.1, 1.0);
                style.pen.opacity = Opacity::new(f).unwrap_or(t.start.pen.opacity);
            }
            None => {}
        }
        self.tune = Some(t);
        if style != self.style() {
            self.wear(style);
        }
        self.show_tune(at);
    }

    /// Ends the drag: `keep`, its values as one change; otherwise those it began with.
    fn tune_end(&mut self, keep: bool) {
        let Some(t) = self.tune else { return };
        let end = self.style();
        self.tune = None;
        (self.style, self.apart) = (t.kept.0, t.kept.2);
        self.own = (self.look_in_hand().map(|(id, _)| id), t.kept.1);
        if keep {
            let mut style = t.start;
            (style.pen.size, style.radius) = (end.pen.size, end.radius);
            self.wear(style);
            if end.pen.opacity != t.start.pen.opacity {
                self.change(Change::Opacity(end.pen.opacity));
            }
        }
        self.scene.draft(&self.sheet, &Draft::default(), &[]);
        self.changed.chrome = true;
    }

    /// The draft of a drag: what the tool draws at its size where the press was, ringed so it shows on any paper,
    /// and the values beside the pointer.
    fn show_tune(&mut self, at: Point2) {
        let (Some(t), Some((control, px))) = (self.tune, self.entry.kind.sized(&self.style())) else { return };
        let units_per_px = 1.0 / self.view.px_per_unit;
        let c = self.view.to_sheet(t.from);
        let r = px * if self.entry.kind.exact() { self.nib() } else { units_per_px } / 2.0;
        let mut parts = Vec::new();
        if control == Control::Size && self.entry.kind.sample_line().is_some() {
            parts.push(Part { geom: Geom::Dots { at: vec![c], r }, colour: paint::colour(self.style().pen) });
        }
        parts.push(circle_guide(c, r + units_per_px, units_per_px));
        parts.push(self.readout(at, px));
        self.scene.draft(&self.sheet, &Draft { parts, hidden: Vec::new() }, &[]);
    }

    /// The size as it lands on the paper and, where the tool reads one, the opacity: text below right of `at`.
    fn readout(&self, at: Point2, px: f64) -> Part {
        let mm = (self.on_paper(px) * 100.0).round() as u64;
        let mut text = format!("{}.{:02} mm", mm / 100, mm % 100);
        if self.entry.kind.controls().contains(&Control::Opacity) {
            let percent = (self.style.pen.opacity.fraction() * 100.0).round() as u32;
            text += &format!("  {percent} %");
        }
        let (em, w) = (READOUT_PX, 0.6 * READOUT_PX * text.chars().count() as f64);
        let o = at + Vec2::new(em, em);
        let s = |x: f64, y: f64| self.view.to_sheet(o + Vec2::new(x, y));
        Part {
            geom: Geom::Text {
                frame: [s(0.0, 0.0), s(em, 0.0), s(0.0, em)],
                corners: [s(0.0, 0.0), s(w, 0.0), s(w, 1.2 * em), s(0.0, 1.2 * em)],
                text,
            },
            colour: crate::tool::GUIDE,
        }
    }
}
