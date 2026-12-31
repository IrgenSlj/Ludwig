//! Tubes, strips and points of light (A3). A light is how a line is drawn, so it is of the pen, as a dash is: the line
//! stays exact, and a copy, a cut and another shape of it keep the light. What shows is derived here: the light on the wall
//! behind, then the thing that gives it.
//!
//! A long tube at height `a` lights the wall at distance `d` by `a / (a² + d²)`, a lamp by `a² / (a² + d²)²`: the sums over
//! the whole tube and over the lamp's face, in closed form. The wall is painted in [`BANDS`] strokes laid over each other,
//! each as wide as the light is still that strong, so every painter and file shows it without a kind of mark of its own.

use crate::dash::Layer;
use crate::model::{Line, Path, Place};
use crate::paint::{self, Geom, Part, Rgba};
use crate::pen::{Colour, Dash, Medium, Pen, Size};
use crate::{Point2, burn, json::names, outline};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path as Laid, Span};

/// What gives the light. Its colour is the pen's, its width the line's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Light {
    /// A bent glass tube with gas that glows.
    #[default]
    Neon,
    /// A tape with a lamp at every step, close enough to light the wall as one line.
    Strip,
    /// Lamps on a wire, each with a light of its own.
    Lamps,
}

names!(Light { Neon: "neon", Strip: "strip", Lamps: "lamps" });

/// A colour of the drawer: the gases and coated tubes of a sign maker, and white lamps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Glow {
    /// Neon itself.
    #[default]
    Red,
    Ruby,
    Gold,
    Green,
    Turquoise,
    Blue,
    Violet,
    Pink,
    Warm,
    Cool,
}

names!(Glow {
    Red: "red",
    Ruby: "ruby",
    Gold: "gold",
    Green: "green",
    Turquoise: "turquoise",
    Blue: "blue",
    Violet: "violet",
    Pink: "pink",
    Warm: "warm_white",
    Cool: "cool_white",
});

impl Glow {
    /// The drawer, top to bottom.
    pub const ALL: [Glow; 10] = [
        Glow::Red,
        Glow::Ruby,
        Glow::Gold,
        Glow::Green,
        Glow::Turquoise,
        Glow::Blue,
        Glow::Violet,
        Glow::Pink,
        Glow::Warm,
        Glow::Cool,
    ];

    pub const fn colour(self) -> Colour {
        Colour(match self {
            Glow::Red => 0xff_4a24,
            Glow::Ruby => 0xf0_1f3f,
            Glow::Gold => 0xff_b020,
            Glow::Green => 0x2e_d868,
            Glow::Turquoise => 0x18_cfc8,
            Glow::Blue => 0x2f_66ff,
            Glow::Violet => 0x8a_4dff,
            Glow::Pink => 0xff_5ab4,
            Glow::Warm => 0xff_dfa8,
            Glow::Cool => 0xd6_e8ff,
        })
    }

    /// The pen a line is lit with: as wide as a finger of a glass tube beside a pencil.
    pub fn pen(self, light: Light) -> Pen {
        let size = Size::new(0.5).unwrap_or_default();
        Pen { medium: Medium::Marker, size, colour: Some(self.colour()), light: Some(light), ..Pen::default() }
    }
}

/// The strokes the light on the wall is laid in.
pub const BANDS: usize = 24;
/// How much of the wall's colour the light takes where it is strongest, and the share of it that is no longer drawn.
const MOST: f64 = 0.5;
const LEAST: f64 = 0.03;
/// The most lamps of one line: a longer one has them further apart.
const LAMPS: f64 = 2_000.0;
/// The tape and the wire.
const HOLDER: Rgba = Rgba(0x3a3b_40ff);

impl Light {
    pub const ALL: [Light; 3] = [Light::Neon, Light::Strip, Light::Lamps];

    /// How far it stands off the wall, and how far apart its lamps are, in widths of the line.
    const fn stands(self) -> (f64, f64) {
        match self {
            Light::Neon => (1.7, 0.0),
            Light::Strip => (1.3, 1.6),
            Light::Lamps => (1.9, 5.0),
        }
    }
}

/// How far a lit line stands off the wall, in its own units.
pub fn height(body: &Path, pen: Pen) -> f64 {
    pen.light.unwrap_or_default().stands().0 * 2.0 * outline::line_radius(pen.medium, pen.size, body.scale)
}

/// A line as it is drawn, lit, burnt or neither.
pub fn path(body: &Path, pen: Pen, place: Place) -> Vec<Part> {
    let plain = paint::path(body, pen, place);
    match (pen.light, &plain.geom) {
        (_, Geom::Path { width, .. }) if let Some(burn) = pen.burn => {
            burn::lines(&[&body.path], place, *width, pen, burn)
        }
        (Some(light), Geom::Path { width, .. }) => lit(&[&body.path], place, *width, plain.colour, light),
        (None, Geom::Path { width, .. }) if let Dash::Made(_) = pen.dash => {
            let along = width / place.scale();
            let layers = pen.dash.layers().into_iter();
            let way = |l: &Layer| Some(Path { path: l.way(&body.path, along)?, ..body.clone() });
            layers
                .filter_map(|l| Some((way(&l)?, l)))
                .map(|(body, l)| {
                    let part = paint::path(&body, Pen { dash: l.dash, ..pen }, place);
                    Part { colour: l.ink(part.colour), ..part }
                })
                .collect()
        }
        _ => vec![plain],
    }
}

/// Straight segments as one path; `None` where two corners are one point.
pub(crate) fn straight(l: &Line) -> Option<Laid> {
    let (start, rest) = l.vertices.split_first()?;
    let to = rest.iter().chain(l.closed.then_some(start)).map(|&to| Span::Line { to });
    Laid::new(*start, &to.collect::<Vec<_>>(), Tol::RESOLUTION).ok()
}

/// Straight segments, lit or burnt; `None` where two corners are one point.
pub(crate) fn line(l: &Line, pen: Pen, place: Place) -> Option<Vec<Part>> {
    Some(path(&Path::new(straight(l)?, l.scale), pen, place))
}

/// Whether these are the parts of a light, which has its own colours on any wall.
pub(crate) fn is(parts: &[Part]) -> bool {
    parts.len() > BANDS
        && parts[0].colour.0 & 0xff < 3
        && parts[..BANDS].iter().all(|p| p.colour.0 >> 8 == parts[0].colour.0 >> 8)
}

/// `colour` with `share` of white in it, as strong as `alpha` of 1.
fn pale(Rgba(colour): Rgba, share: f64) -> Rgba {
    let mix = |shift: u32| {
        let c = f64::from(colour >> shift & 0xff);
        ((c + (255.0 - c) * share).round() as u32) << shift
    };
    Rgba(mix(24) | mix(16) | mix(8) | (colour & 0xff))
}

/// Lines lit together, `width` wide on the sheet.
pub fn lit(paths: &[&Laid], place: Place, width: f64, colour: Rgba, light: Light) -> Vec<Part> {
    let (height, step) = light.stands();
    let lamps: Vec<Point2> =
        if step > 0.0 { paths.iter().flat_map(|p| lamps(p, place, step * width)).collect() } else { Vec::new() };
    let mut out = Vec::new();
    let line = |out: &mut Vec<Part>, wide: f64, colour: Rgba| {
        for p in paths {
            let geom = Geom::Path { path: (*p).clone(), place, width: wide, dash: Dash::Solid };
            out.push(Part { geom, colour });
        }
    };
    let dots = |out: &mut Vec<Part>, r: f64, colour: Rgba| {
        out.push(Part { geom: Geom::Dots { at: lamps.clone(), r }, colour });
    };
    let strong = f64::from(colour.0 & 0xff) / 255.0 * MOST;
    let mut through = 1.0;
    for band in 1..=BANDS {
        // Fine steps far out, where a band is wide and its edge would show; then the distance where the light is that strong.
        let step = |n: f64| (n / BANDS as f64) * (n / BANDS as f64);
        let share = LEAST + (1.0 - LEAST) * step(band as f64 - 0.5);
        let falls = if light == Light::Lamps { share.sqrt() } else { share };
        let reach = height * width * (1.0 / falls - 1.0).sqrt();
        let left = 1.0 - strong * step(band as f64);
        // Whole steps of the painter's 255, what one rounds away made good by the next.
        let alpha = (255.0 * (1.0 - left / through)).round();
        through *= 1.0 - alpha / 255.0;
        let ink = Rgba(colour.0 & !0xff | alpha as u32);
        if light == Light::Lamps { dots(&mut out, reach, ink) } else { line(&mut out, 2.0 * reach, ink) }
    }
    match light {
        Light::Neon => {
            line(&mut out, width, colour);
            line(&mut out, 0.62 * width, pale(colour, 0.45));
            line(&mut out, 0.3 * width, pale(colour, 0.85));
        }
        Light::Strip => {
            line(&mut out, 1.15 * width, pale(colour, 0.25));
            dots(&mut out, 0.3 * width, pale(colour, 0.9));
        }
        Light::Lamps => {
            line(&mut out, 0.18 * width, HOLDER);
            dots(&mut out, 0.6 * width, colour);
            dots(&mut out, 0.32 * width, pale(colour, 0.85));
        }
    }
    out
}

/// Where the lamps of a line stand: evenly, about `step` apart, with one at each end.
fn lamps(path: &Laid, place: Place, step: f64) -> Vec<Point2> {
    let long: f64 = path.curves().iter().map(|c| c.length()).sum::<f64>() * place.scale();
    let count = (long / step).round().clamp(1.0, LAMPS) as u32;
    let mut at: Vec<Point2> =
        ludwig_plane::parts::even(path, count).iter().map(|s| path.curves()[s.span].at(s.t)).collect();
    if path.circle().is_none() {
        at.insert(0, path.start());
        if !path.closed() {
            at.push(path.end());
        }
    }
    at.into_iter().map(|p| place.apply(p)).collect()
}
