//! A page saved as PDF (M14, 14.5). One page whose media box is the paper in points; its content draws in paper mm
//! under one transform that also turns y down, so its numbers are the SVG's. PDF has no arc: an arc is cubics of at
//! most a sixteenth of a turn, a circle sixteen, each within 6.7e-8 of its radius (40 nm on a 600 mm circle). The
//! lettering is strokes, so no font is needed. A measure viewport over the page carries the sheet's scale, so a reader's measuring tool reads model
//! mm. Numbers are the shortest decimals that read back (`svg::num`), so the bytes are the same on every platform.

use super::pack::packed;
use super::svg::{num, opacity};
use super::{Ink, Mark, Page, Picture};
use crate::paint::Rgba;
use crate::{Point2, Vec2};
use ludwig_math::num::{cos, sin};
use ludwig_plane::curve::{Arc, Curve};
use ludwig_plane::path::Path;
use std::f64::consts::FRAC_PI_8;
use std::fmt::Write;

/// Points in a mm: a point is 1/72 inch.
pub const PT: f64 = 72.0 / 25.4;

/// The page as a PDF file.
pub fn pdf(page: &Page) -> Vec<u8> {
    let (w, h) = (page.size.x * PT, page.size.y * PT);
    let mut alphas = Vec::new();
    let body = content(page, &mut alphas);
    let mut resources = String::new();
    let pressed = page.marks.iter().any(|m| m.ink == Ink::Press(true));
    if pressed || !alphas.is_empty() {
        resources.push_str("/ExtGState <<");
        if pressed {
            resources.push_str(" /m << /BM /Multiply >>");
        }
        for a in &alphas {
            let _ = write!(resources, " /a{a} << /CA {o} /ca {o} >>", o = num(opacity(*a)));
        }
        resources.push_str(" >> ");
    }
    let pictures: Vec<&Picture> =
        page.marks.iter().filter_map(|m| if let Ink::Picture(p) = &m.ink { Some(p) } else { None }).collect();
    if !pictures.is_empty() {
        resources.push_str("/XObject <<");
        for i in 0..pictures.len() {
            let _ = write!(resources, " /p{i} {} 0 R", FIRST + 2 * i);
        }
        resources.push_str(" >> ");
    }
    let measure = page.scale.map(|s| viewport(w, h, s)).unwrap_or_default();
    let mut objects: Vec<Vec<u8>> = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << {resources}>> /Contents 4 0 R{measure} >>",
            num(w),
            num(h)
        ),
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()),
    ]
    .map(String::into_bytes)
    .into();
    objects.extend(pictures.iter().enumerate().flat_map(|(i, p)| picture(p, FIRST + 2 * i + 1)));
    // Every byte is ASCII but a picture's, so without one the header needs no binary comment and the file reads as text.
    let mut out = b"%PDF-1.7\n".to_vec();
    if !pictures.is_empty() {
        out.extend(b"%\xe2\xe3\xcf\xd3\n");
    }
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for a in at {
        let _ = writeln!(tail, "{a:010} 00000 n ");
    }
    let _ = write!(tail, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1);
    out.extend_from_slice(tail.as_bytes());
    out
}

/// The number of the first picture's object: the catalogue, the pages, the page and its content come before.
const FIRST: usize = 5;

/// A picture's colours, and how much each cell covers as the object after it, numbered `mask`.
fn picture(p: &Picture, mask: usize) -> [Vec<u8>; 2] {
    let (wide, high) = (p.wide, p.cells.len() / 4 / p.wide);
    let object = |space: &str, more: &str, bytes: Vec<u8>| {
        let bytes = packed(&bytes);
        let mut out = format!(
            "<< /Type /XObject /Subtype /Image /Width {wide} /Height {high} /ColorSpace /{space} /BitsPerComponent 8{more} /Filter /FlateDecode /Length {} >>\nstream\n",
            bytes.len()
        )
        .into_bytes();
        out.extend(bytes);
        out.extend(b"\nendstream");
        out
    };
    let colours = p.cells.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    let covers = p.cells.iter().skip(3).step_by(4).copied().collect();
    [object("DeviceRGB", &format!(" /SMask {mask} 0 R"), colours), object("DeviceGray", "", covers)]
}

/// A viewport over the whole page whose measure is the sheet's scale: a point of paper is `25.4 / 72 × N` model mm.
fn viewport(w: f64, h: f64, scale: f64) -> String {
    let format = |unit: &str, c: f64| format!("[<< /Type /NumberFormat /U ({unit}) /C {} >>]", num(c));
    format!(
        " /VP [<< /Type /Viewport /BBox [0 0 {} {}] /Measure << /Type /Measure /Subtype /RL /R (1 mm = {} mm) /X {} /D {} /A {} >> >>]",
        num(w),
        num(h),
        num(scale),
        format("mm", scale / PT),
        format("mm", 1.0),
        format("sq mm", 1.0),
    )
}

/// The content stream: paper mm from the top left, y down, round caps and joins; each mark in its own state. White paper comes first: without it a
/// converter gives a picture that is clear all over, which many programs show black (5.11).
fn content(page: &Page, alphas: &mut Vec<u32>) -> String {
    let mut out = format!("{} 0 0 {} 0 {} cm 1 J 1 j\n", num(PT), num(-PT), num(page.size.y * PT));
    let _ = writeln!(out, "1 g 0 0 {} {} re f 0 g", num(page.size.x), num(page.size.y));
    let mut pictures = 0;
    for m in &page.marks {
        mark(&mut out, m, alphas, &mut pictures);
    }
    out
}

/// A mark's operators; of pictures, `pictures` came before.
fn mark(out: &mut String, m: &Mark, alphas: &mut Vec<u32>, pictures: &mut usize) {
    if let Ink::Clip(ring) = &m.ink {
        if ring.is_empty() {
            return out.push_str("Q\n");
        }
        out.push_str("q ");
        self::ring(out, ring);
        return out.push_str("W n\n");
    }
    if let Ink::Press(on) = m.ink {
        return out.push_str(if on { "q /m gs\n" } else { "Q\n" });
    }
    out.push_str("q ");
    let alpha = m.colour.0 & 0xff;
    if alpha != 0xff {
        if !alphas.contains(&alpha) {
            alphas.push(alpha);
        }
        let _ = write!(out, "/a{alpha} gs ");
    }
    match &m.ink {
        Ink::Stroke { path, width, dash } => {
            pen(out, m.colour, *width, dash);
            shape(out, path);
            out.push('S');
        }
        Ink::Segments { segs, width } => {
            pen(out, m.colour, *width, &[]);
            for [a, b] in segs {
                let _ = write!(out, "{} m {} l ", pt(*a), pt(*b));
            }
            out.push('S');
        }
        Ink::Fill { rings, even_odd } => {
            let _ = write!(out, "{} rg ", rgb(m.colour));
            rings.iter().filter(|r| r.len() > 1).for_each(|r| ring(out, r));
            out.push_str(if *even_odd { "f*" } else { "f" });
        }
        Ink::Dots { at, r } => {
            // A touch of the round pen each: a line of no length, which a reader fills as a circle (ISO 32000, 8.5.3.2).
            pen(out, m.colour, 2.0 * r, &[]);
            for c in at {
                let at = pt(*c);
                let _ = write!(out, "{at} m {at} l ");
            }
            out.push('S');
        }
        // A picture is a unit square with its top row at 1, and y runs down here.
        Ink::Picture(p) => {
            let (Vec2 { x: w, y: h }, at) = (p.size, pt(Point2::new(p.at.x, p.at.y + p.size.y)));
            let _ = write!(out, "{} 0 0 {} {at} cm /p{pictures} Do", num(w), num(-h));
            *pictures += 1;
        }
        Ink::Clip(_) | Ink::Press(_) => {}
    }
    out.push_str(" Q\n");
}

/// A closed ring as a path, not yet painted.
fn ring(out: &mut String, ring: &[Point2]) {
    for (i, p) in ring.iter().enumerate() {
        let _ = write!(out, "{} {} ", pt(*p), if i == 0 { "m" } else { "l" });
    }
    out.push_str("h ");
}

fn pen(out: &mut String, colour: Rgba, width: f64, dash: &[f64]) {
    let dash: Vec<String> = dash.iter().map(|d| num(*d)).collect();
    let _ = write!(out, "{} RG {} w [{}] 0 d ", rgb(colour), num(width), dash.join(" "));
}

fn rgb(c: Rgba) -> String {
    let part = |shift: u32| num(f64::from((c.0 >> shift) & 0xff) / 255.0);
    format!("{} {} {}", part(24), part(16), part(8))
}

fn pt(p: Point2) -> String {
    format!("{} {}", num(p.x), num(p.y))
}

/// A path's operators: segments as lines, arcs and free curves as cubics, a full circle as sixteen; closed by `h`.
fn shape(out: &mut String, path: &Path) {
    if let Some(c) = path.circle() {
        circle(out, c.center(), c.radius());
        return;
    }
    let _ = write!(out, "{} m ", pt(path.start()));
    for c in path.curves() {
        match c {
            Curve::Arc(a) => cubics(out, a),
            Curve::Seg(s) => {
                let _ = write!(out, "{} l ", pt(s.b()));
            }
            Curve::Free(f) => {
                for [a, b, to] in f.cubics() {
                    let _ = write!(out, "{} {} {} c ", pt(a), pt(b), pt(to));
                }
            }
            Curve::Circle(_) => {}
        }
    }
    if path.closed() {
        out.push_str("h ");
    }
}

/// How many cubics an arc is drawn with: each at most a sixteenth of a turn.
pub fn pieces(a: &Arc) -> usize {
    (a.sweep().abs() / FRAC_PI_8 - 1e-9).ceil().max(1.0) as usize
}

/// The handle length of a cubic for a turn of `angle` on a unit circle: 4/3 tan(angle / 4).
fn handle(angle: f64) -> f64 {
    4.0 / 3.0 * sin(angle / 4.0) / cos(angle / 4.0)
}

fn cubics(out: &mut String, a: &Arc) {
    let n = pieces(a);
    let k = handle(a.sweep().abs() / n as f64) * a.radius();
    for i in 0..n {
        let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let (p0, p3) = (a.at(t0), a.at(t1));
        let (c1, c2) = (p0 + a.tangent(t0).vec() * k, p3 - a.tangent(t1).vec() * k);
        let _ = write!(out, "{} {} {} c ", pt(c1), pt(c2), pt(p3));
    }
}

/// A full circle from its rightmost point, angle growing, in sixteen cubics, closed.
fn circle(out: &mut String, c: Point2, r: f64) {
    let on = |i: usize| match i % 16 {
        0 => (Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)),
        i => {
            let t = i as f64 * FRAC_PI_8;
            (Vec2::new(cos(t), sin(t)), Vec2::new(-sin(t), cos(t)))
        }
    };
    let k = handle(FRAC_PI_8) * r;
    let _ = write!(out, "{} m ", pt(c + Vec2::new(r, 0.0)));
    for i in 0..16 {
        let ((u0, d0), (u1, d1)) = (on(i), on(i + 1));
        let _ = write!(out, "{} {} {} c ", pt(c + u0 * r + d0 * k), pt(c + u1 * r - d1 * k), pt(c + u1 * r));
    }
    out.push_str("h ");
}
