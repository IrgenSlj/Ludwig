//! What a painter draws for an item: filled ink outlines, hatch rings and marks, note paper and text, each with a
//! colour.
//!
//! Geometry is in sheet units with the item's placement applied, so a painter needs only the view transform. The
//! colour of every mark is worked out here, once, so every client paints the same ink.

use crate::collage;
use crate::dash::{self, Measure, Piece};
use crate::dimension;
use crate::hatch::{self, Mark};
use crate::hit::{Take, Window};
use crate::light;
use crate::media;
use crate::model::{
    BASELINE, Body, CAPITAL, Construction, Dimension, Fill, Hatch, Item, Line, NOTE_LINE, Note, Path, Place, Sticky,
};
use crate::outline::{self, Kept, Node};
use crate::pen::{Colour, Dash, Outline, Pen, Size};
use crate::{Dir2, Point2, Vec2};
use crate::{burn, screen, typed};
use ludwig_plane::letter;

/// A colour as `0xRRGGBBAA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u32);

/// The colours a pen offers besides its medium's own, by name: ink and graphite, then bright hues held a little
/// short of full colour so they sit on paper, then white, light grey, beige, and yellow and red at their fullest.
pub const PALETTE: [(&str, Colour); 14] = [
    ("Ink", Colour(0x1e_2026)),
    ("Graphite", Colour(0x5b_6068)),
    ("Cobalt", Colour(0x32_66c4)),
    ("Teal", Colour(0x1c_8f88)),
    ("Leaf", Colour(0x4d_963c)),
    ("Saffron", Colour(0xd9_951c)),
    ("Vermilion", Colour(0xd9_542e)),
    ("Rose", Colour(0xc9_497a)),
    ("Violet", Colour(0x6f_52be)),
    ("White", Colour(0xff_ffff)),
    ("Light grey", Colour(0xc9_ccd1)),
    ("Beige", Colour(0xe6_d8bd)),
    ("Yellow", Colour(0xff_dd00)),
    ("Red", Colour(0xff_0000)),
];

/// The paper of a sticky note.
pub fn sticky(s: Sticky) -> Colour {
    match s {
        Sticky::Butter => Colour(0xf7_e8a4),
        Sticky::Rose => Colour(0xf6_cad6),
        Sticky::Mint => Colour(0xcb_ebd6),
        Sticky::Sky => Colour(0xcc_e0f7),
    }
}

/// What a selection is outlined in.
pub const SELECT: Rgba = Rgba(0x3266_c4ff);
/// What lies under a line that is chosen, wider than the line, to set it off from the sheet.
pub const CASING: Rgba = Rgba(0xfdfc_f8eb);
/// What goes along with a line that is moved, and its edge.
pub const PICKED_LIT: Rgba = Rgba(0xa9c2_f0ff);
pub const PICKED_LINE: Rgba = Rgba(0x1d3f_86ff);

/// How much of its ink a mark on a faded layer keeps, of 255: 30 %, on the drawing and on paper.
const FAINT: u32 = 77;

/// Marks as a faded layer shows them.
pub(crate) fn faint(parts: &mut [Part]) {
    for part in parts {
        part.colour = Rgba(part.colour.0 & !0xff | ((part.colour.0 & 0xff) * FAINT / 255));
    }
}

/// The pen colour and its stored opacity. The medium supplies the colour when omitted.
pub fn colour(pen: Pen) -> Rgba {
    let m = media::of(pen.medium);
    Rgba((pen.colour.unwrap_or(m.ink).0 & 0xff_ffff) << 8 | u32::from(pen.opacity.alpha()))
}

/// Screen px a hatch line is wide at the zoom the fill was drawn at, at size medium.
pub const HATCH_PX: f64 = 0.9;

/// One thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    /// A closed outline, filled with the non-zero rule.
    Ink(Vec<Point2>),
    /// The stretches of one stroke that crossed papers: closed outlines filled together with the non-zero rule, so
    /// its ink stays even where they cross. `cut`: the painter shows only what lies on the sheet's paper.
    Stretches { rings: Vec<Vec<Point2>>, cut: bool },
    /// Closed rings, filled together with the even-odd rule.
    Rings(Vec<Vec<Point2>>),
    /// Separate segments stroked at a width in sheet units.
    Lines { segs: Vec<[Point2; 2]>, width: f64 },
    /// An analytic centreline with a uniform nib. The painter strokes its circular arcs.
    Path { path: ludwig_plane::path::Path, place: Place, width: f64, dash: Dash },
    /// A line without end through `at`, or from there along `along` alone, as wide on the screen at any zoom. The painter draws
    /// what the window shows of it, and nothing on a print.
    Endless { at: Point2, along: Vec2, both: bool },
    /// Round dots of a radius in sheet units.
    Dots { at: Vec<Point2>, r: f64 },
    /// A closed outline stroked thin and dashed (a lasso, a selection).
    Frame(Vec<Point2>),
    /// Lines of text. `frame` is the first line's top left, then that point moved one em along the line and one
    /// em down the page, all placed: the painter sets text at size 1 in that frame. `corners` bound it.
    Text { frame: [Point2; 3], corners: [Point2; 4], text: String },
    /// A round lens of radius `r` about `c`: the painter shows what lies beneath it `power` times larger, under
    /// the part's colour as a tint, and smaller through a thick glass edge `edge` wide inside the rim (0 for none).
    Lens { c: Point2, r: f64, power: f64, edge: f64 },
    /// A kept picture: the painter lays the bytes named by `hash` on its corners, clockwise from the top left.
    Image { corners: [Point2; 4], hash: String },
    /// What follows shows only inside this closed ring, until an empty one.
    Clip(Vec<Point2>),
    /// What follows is printed: each ink multiplies with what lies under it, until this says no more.
    Press(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub geom: Geom,
    pub colour: Rgba,
}

/// A window as drawn while it is dragged: a thin solid ring where it takes what lies inside, a dashed one where it
/// takes what it touches. `units_per_px` sets the solid ring's width at one screen px.
pub fn window(w: &Window, units_per_px: f64, colour: Rgba) -> Part {
    let ring = w.ring();
    let geom = match w.take() {
        Take::Touch => Geom::Frame(ring),
        Take::Inside => {
            let segs = (0..ring.len()).map(|i| [ring[i], ring[(i + 1) % ring.len()]]).collect();
            Geom::Lines { segs, width: units_per_px }
        }
    };
    Part { geom, colour }
}

impl Part {
    /// Every point of the part, for bounds.
    pub fn points(&self) -> Box<dyn Iterator<Item = Point2> + '_> {
        match &self.geom {
            Geom::Ink(p) | Geom::Frame(p) | Geom::Clip(p) | Geom::Dots { at: p, .. } => Box::new(p.iter().copied()),
            Geom::Rings(rings) | Geom::Stretches { rings, .. } => Box::new(rings.iter().flatten().copied()),
            Geom::Lines { segs, .. } => Box::new(segs.iter().flatten().copied()),
            Geom::Path { path, place, .. } => Box::new(
                std::iter::once(place.apply(path.start()))
                    .chain(crate::hit::path_bounds(path, *place).into_iter().flat_map(|b| [b.min, b.max])),
            ),
            Geom::Press(_) => Box::new(std::iter::empty()),
            Geom::Endless { at, .. } => Box::new(std::iter::once(*at)),
            Geom::Text { frame, corners, .. } => Box::new(frame.iter().chain(corners).copied()),
            Geom::Lens { c, r, .. } => Box::new([*c - Vec2::new(*r, *r), *c + Vec2::new(*r, *r)].into_iter()),
            Geom::Image { corners, .. } => Box::new(corners.iter().copied()),
        }
    }

    /// The part moved by `d`.
    pub fn moved(&self, d: Vec2) -> Part {
        let f = |p: &Point2| *p + d;
        let all = |ps: &[Point2]| ps.iter().map(f).collect();
        let geom = match &self.geom {
            Geom::Ink(p) => Geom::Ink(all(p)),
            Geom::Frame(p) => Geom::Frame(all(p)),
            Geom::Clip(p) => Geom::Clip(all(p)),
            Geom::Press(on) => Geom::Press(*on),
            Geom::Rings(rings) => Geom::Rings(rings.iter().map(|r| all(r)).collect()),
            Geom::Stretches { rings, cut } => {
                Geom::Stretches { rings: rings.iter().map(|r| all(r)).collect(), cut: *cut }
            }
            Geom::Lines { segs, width } => {
                Geom::Lines { segs: segs.iter().map(|s| s.map(|p| f(&p))).collect(), width: *width }
            }
            Geom::Path { path, place, width, dash } => {
                Geom::Path { path: path.clone(), place: Place::translate(d).after(place), width: *width, dash: *dash }
            }
            Geom::Endless { at, along, both } => Geom::Endless { at: f(at), along: *along, both: *both },
            Geom::Dots { at, r } => Geom::Dots { at: all(at), r: *r },
            Geom::Text { frame, corners, text } => {
                Geom::Text { frame: frame.map(|p| f(&p)), corners: corners.map(|p| f(&p)), text: text.clone() }
            }
            Geom::Lens { c, r, power, edge } => Geom::Lens { c: f(c), r: *r, power: *power, edge: *edge },
            Geom::Image { corners, hash } => Geom::Image { corners: corners.map(|p| f(&p)), hash: hash.clone() },
        };
        Part { geom, colour: self.colour }
    }
}

/// The ink of a centreline (already placed), broken by the pen's dash.
pub fn line(nodes: &[Node], pen: Pen) -> Vec<Part> {
    let whole = Measure::of(nodes);
    let mut out: Vec<Part> = Vec::new();
    for layer in pen.dash.layers() {
        let colour = layer.ink(colour(pen));
        let mut dots = Vec::new();
        for p in dash::split_from(nodes, layer, 0.0, whole) {
            match p {
                Piece::Run(run) => out.push(Part { geom: Geom::Ink(outline::outline(&run)), colour }),
                Piece::Dot(at) => dots.push(at),
            }
        }
        if !dots.is_empty() {
            out.push(Part { geom: Geom::Dots { at: dots, r: whole.width / 2.0 }, colour });
        }
    }
    out
}

/// The ink of a stroke's stretches on one sheet, broken by the pen's dash as the whole stroke is.
pub fn stretches(all: &[Kept], pen: Pen) -> Vec<Part> {
    let r = all.first().map_or(0.0, |s| s.whole.width / 2.0);
    let mut out = Vec::new();
    for layer in pen.dash.layers() {
        let colour = layer.ink(colour(pen));
        let (mut rings, mut dots) = (Vec::new(), Vec::new());
        for s in all {
            for piece in dash::split_from(&s.nodes, layer, s.before, s.whole) {
                match piece {
                    Piece::Run(run) => rings.push(outline::outline(&run)),
                    Piece::Dot(at) => dots.push(at),
                }
            }
        }
        let ink = (!rings.is_empty()).then_some(Geom::Stretches { rings, cut: false });
        let dots = (!dots.is_empty()).then_some(Geom::Dots { at: dots, r });
        out.extend(ink.into_iter().chain(dots).map(|geom| Part { geom, colour }));
    }
    out
}

/// A stroke's stretches as they are shown on a paper whose edge cuts them.
pub fn cut(mut parts: Vec<Part>) -> Vec<Part> {
    for p in &mut parts {
        if let Geom::Stretches { cut, .. } = &mut p.geom {
            *cut = true;
        }
    }
    parts
}

/// What to draw for an item, with its placement applied.
pub fn item(item: &Item, line: &[Node]) -> Vec<Part> {
    let place = item.place;
    let pen = item.pen();
    match &item.body {
        Body::Line(l) if pen.light.is_some() || pen.burn.is_some() => {
            light::line(l, pen, place).unwrap_or_else(|| self::line(line, pen))
        }
        Body::Stroke(_) | Body::Line(_) => self::line(line, pen),
        Body::Construction(c) => vec![construction(c, pen, &place)],
        Body::Path(p) => light::path(p, pen, place),
        Body::Hatch(f) => hatch(f, pen, &|p| place.apply(p), place.scale()),
        Body::Note(n) => note(n, pen, &place),
        Body::Dimension(d) => dimension(d, pen, &place),
        Body::Image(i) => {
            let geom = Geom::Image { corners: i.corners().map(|c| place.apply(c)), hash: i.hash.clone() };
            vec![Part { geom, colour: colour(pen) }]
        }
        // Drawn from its figure, which only the book has: [`crate::placed`].
        Body::View(_) => Vec::new(),
    }
}

/// A construction line in its pen's colour at half strength, so it stays behind what is drawn on it.
pub fn construction(c: &Construction, pen: Pen, place: &Place) -> Part {
    let Construction { at, along, both } = c.placed(place);
    let Rgba(ink) = colour(pen);
    Part { geom: Geom::Endless { at, along, both }, colour: Rgba((ink & !0xff) | ((ink & 0xff) / 2)) }
}

/// One stroked path for both the drafting preview and the committed scene.
pub fn path(body: &Path, pen: Pen, place: Place) -> Part {
    let k = place.scale();
    let width = 2.0 * outline::line_radius(pen.medium, pen.size, body.scale) * k;
    Part { geom: Geom::Path { path: body.path.clone(), place, width, dash: pen.dash }, colour: colour(pen) }
}

/// What a dimension draws, in the pen's colour: its lines and arcs as wide as a line of the pen, its ticks twice as
/// wide, its arrowheads filled, then its number.
pub fn dimension(d: &Dimension, pen: Pen, place: &Place) -> Vec<Part> {
    let d = d.placed(place);
    let c = colour(pen);
    let w = 2.0 * outline::line_radius(pen.medium, pen.size, d.scale);
    let marks = dimension::marks(&d);
    let mut out = Vec::new();
    if !marks.lines.is_empty() {
        out.push(Part { geom: Geom::Lines { segs: marks.lines, width: w }, colour: c });
    }
    for [start, center, to] in marks.arcs {
        let arc = ludwig_plane::path::Span::Arc { center, to, ccw: true };
        if let Ok(path) = ludwig_plane::path::Path::new(start, &[arc], ludwig_math::tol::Tol::RESOLUTION) {
            out.push(Part {
                geom: Geom::Path { path, place: Place::IDENTITY, width: w, dash: Dash::Solid },
                colour: c,
            });
        }
    }
    if !marks.ticks.is_empty() {
        out.push(Part { geom: Geom::Lines { segs: marks.ticks, width: 2.0 * w }, colour: c });
    }
    if !marks.heads.is_empty() {
        out.push(Part { geom: Geom::Rings(marks.heads.iter().map(|h| h.to_vec()).collect()), colour: c });
    }
    if d.unresolved || !d.text.is_empty() {
        out.extend(number(&d, c));
    }
    out
}

/// A dimension's number in the lettering, its line a tenth of its height; in the hand's font where the lettering
/// cannot set it (a character it lacks, or a height under the tolerance).
fn number(d: &Dimension, colour: Rgba) -> Vec<Part> {
    let (s, text, h) = (dimension::slot(d), dimension::shown(d), dimension::height(d));
    match letter::set(&text, h, s.at, s.along, letter::Anchor::Start) {
        Ok(set) => {
            let width = letter::LINE * h / letter::HEIGHT;
            let stroke =
                |path| Part { geom: Geom::Path { path, place: Place::IDENTITY, width, dash: Dash::Solid }, colour };
            set.paths.into_iter().map(stroke).collect()
        }
        Err(_) => vec![Part { geom: Geom::Text { frame: s.frame, corners: s.corners, text }, colour }],
    }
}

/// What a note draws: a sticky note's paper with a faint shadow, then its text in the pen's colour, in the hand's
/// font; a label's as the lettering's strokes, each a tenth of its height wide.
pub fn note(n: &Note, pen: Pen, place: &Place) -> Vec<Part> {
    let mut out = Vec::new();
    let corners = n.corners().map(|p| place.apply(p));
    if let Some(s) = n.sticky {
        let lift = Vec2::new(0.12 * n.em, -0.18 * n.em);
        let shadow = n.corners().map(|p| place.apply(p + lift)).to_vec();
        out.push(Part { geom: Geom::Rings(vec![shadow]), colour: collage::SHADOW });
        out.push(Part {
            geom: Geom::Rings(vec![corners.to_vec()]),
            colour: Rgba(sticky(s).0 << 8 | u32::from(pen.opacity.alpha())),
        });
    }
    let at = n.text_at();
    if n.typed
        && let Some(struck) = typed::paint(n, colour(pen), place)
    {
        out.extend(struck);
        return out;
    }
    if n.lettered
        && let Some(strokes) = lettered(n, at)
    {
        let width = letter::LINE * CAPITAL * n.em / letter::HEIGHT * place.scale();
        let all: Vec<_> = strokes.iter().collect();
        if let Some(burn) = pen.burn {
            out.extend(burn::lines(&all, *place, width, pen, burn));
            return out;
        }
        if let Some(light) = pen.light {
            out.extend(light::lit(&all, *place, width, colour(pen), light));
            return out;
        }
        let stroke =
            |path| Part { geom: Geom::Path { path, place: *place, width, dash: Dash::Solid }, colour: colour(pen) };
        out.extend(strokes.into_iter().map(stroke));
        return out;
    }
    let frame = [at, Point2::new(at.x + n.em, at.y), Point2::new(at.x, at.y - n.em)].map(|p| place.apply(p));
    out.push(Part { geom: Geom::Text { frame, corners, text: n.text.clone() }, colour: colour(pen) });
    out
}

/// A label's strokes, its first line's top left at `at`; `None` where the lettering cannot set it.
pub(crate) fn lettered(n: &Note, at: Point2) -> Option<Vec<ludwig_plane::path::Path>> {
    let mut out = Vec::new();
    for (i, line) in n.text.split('\n').enumerate() {
        let base = Point2::new(at.x, at.y - (i as f64 * NOTE_LINE + BASELINE) * n.em);
        out.extend(letter::set(line, CAPITAL * n.em, base, Dir2::X, letter::Anchor::Start).ok()?.paths);
    }
    Some(out)
}

/// A reading's text with its top left at `at`, at the note size of the pen's size and in its colour, `units_per_px`
/// sheet units to a screen px: a label a tool shows and never keeps.
pub fn label(text: String, at: Point2, pen: Pen, units_per_px: f64) -> Vec<Part> {
    let em = crate::pen::em_px(pen.size) * units_per_px;
    note(&Note::sized(text, at, em, None, None), pen, &Place::IDENTITY)
}

/// The authored region or its hatch marks, with the pen opacity and optional boundary.
pub fn hatch(f: &Hatch, pen: Pen, place: &dyn Fn(Point2) -> Point2, k: f64) -> Vec<Part> {
    if let Fill::Paper(cut) = &f.fill {
        return collage::parts(f, cut, pen, place, k);
    }
    if let Fill::Screen(pulled) = &f.fill {
        return screen::parts(f, pulled, pen, place, k);
    }
    if pen.burn.is_some() && hatch::families(f).is_empty() {
        return burn::area(f, pen, place, k);
    }
    let c = colour(pen);
    let size: Size = pen.size;
    let rings = hatch::drawn(f, f.scale);
    let rings: Vec<Vec<Point2>> = rings.into_iter().map(|r| r.into_iter().map(place).collect()).collect();
    let mut out = boundary(&rings, pen, f.scale * k);
    if matches!(pen.outline, Outline::Alone(_)) {
        return out;
    }
    if hatch::families(f).is_empty() {
        out.insert(0, Part { geom: Geom::Rings(rings), colour: c });
        return out;
    }
    let width = HATCH_PX * size.factor() * f.scale * k;
    let (mut segs, mut dots) = (Vec::new(), Vec::new());
    for m in hatch::marks(f, size) {
        match m {
            Mark::Dash(a, b) => segs.push([place(a), place(b)]),
            Mark::Dot(p) => dots.push(place(p)),
        }
    }
    let mut fill = Vec::new();
    if !segs.is_empty() {
        fill.push(Part { geom: Geom::Lines { segs, width }, colour: c });
    }
    if !dots.is_empty() {
        fill.push(Part { geom: Geom::Dots { at: dots, r: width }, colour: c });
    }
    fill.append(&mut out);
    fill
}

/// A hatch's outline (H10): each placed ring drawn as a closed solid line of the pen at `scale` sheet units per px,
/// in the outline's colour; nothing when it has none.
fn boundary(rings: &[Vec<Point2>], pen: Pen, scale: f64) -> Vec<Part> {
    let Some(colour) = pen.outline.line() else { return Vec::new() };
    let pen = Pen { colour, dash: Dash::Solid, ..pen };
    rings
        .iter()
        .flat_map(|r| {
            let ring = Line { vertices: r.clone(), closed: true, scale };
            line(&outline::line_nodes(pen.medium, pen.size, &ring), pen)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pen::Medium;

    #[test]
    fn stored_opacity_sets_alpha_for_every_medium_and_colour() {
        use crate::pen::Opacity;

        for medium in Medium::ALL {
            let pen = Pen { medium, colour: Some(Colour(0xa8_4a2c)), ..Pen::default() };
            assert_eq!(colour(pen), Rgba(0xa84a_2cff));
            assert_eq!(colour(Pen { opacity: Opacity::new(0.4).unwrap(), ..pen }), Rgba(0xa84a_2c66));
        }
    }

    #[test]
    fn a_solid_hatch_uses_the_stored_opacity_and_a_pattern_has_no_tint() {
        use crate::model::Fill;
        use crate::pen::Opacity;

        let mut h = Hatch {
            boundary: vec![Point2::ORIGIN, Point2::new(10.0, 0.0), Point2::new(10.0, 10.0), Point2::new(0.0, 10.0)],
            holes: vec![],
            spans: vec![],
            fill: Fill::Pattern(hatch::Pattern::Solid),
            scale: 1.0,
        };
        let pen = Pen { outline: Outline::None, ..Pen::default() };
        let opaque = hatch(&h, pen, &|p| p, 1.0);
        assert!(matches!(opaque.as_slice(), [Part { geom: Geom::Rings(_), .. }]));
        assert_eq!(opaque[0].colour.0 & 255, 255);
        let faded = hatch(&h, Pen { opacity: Opacity::new(0.4).unwrap(), ..pen }, &|p| p, 1.0);
        assert_eq!(faded[0].colour.0 & 255, 102);

        h.fill = Fill::Pattern(hatch::Pattern::Lines45);
        let patterned = hatch(&h, pen, &|p| p, 1.0);
        assert!(matches!(patterned.as_slice(), [Part { geom: Geom::Lines { .. }, .. }]));
    }

    #[test]
    fn a_dashed_line_is_several_inks() {
        let nodes: Vec<Node> = (0..=20).map(|i| Node { at: Point2::new(i as f64, 0.0), r: 0.5 }).collect();
        let solid = line(&nodes, Pen::default());
        assert_eq!(solid.len(), 1);
        let dashed = line(&nodes, Pen { dash: crate::pen::Dash::Dashed, ..Pen::default() });
        assert_eq!(dashed.len(), 2);
        let dotted = line(&nodes, Pen { dash: crate::pen::Dash::Dotted, ..Pen::default() });
        assert!(matches!(&dotted[..], [Part { geom: Geom::Dots { at, .. }, .. }] if at.len() == 7));
    }
}
