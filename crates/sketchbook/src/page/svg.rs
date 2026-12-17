//! A page saved as SVG (M14, 14.2). The root is sized in mm and its view box counts the same mm, so one user unit
//! is one paper mm: a reader that knows millimetres draws the page at true size, and none has to guess a pixel's.
//! An arc is arcs about its own centre, its turn in the flags; a circle is a circle. Numbers are the shortest decimals that read
//! back to the same bits, with no exponent and no -0, so the bytes are the same on every platform. The lettering is
//! strokes, so no font is needed. Each mark is one element on one line, in paint order.

use super::{Ink, Mark, Page};
use crate::Point2;
use crate::paint::Rgba;
use ludwig_plane::curve::Arc;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use std::f64::consts::FRAC_PI_2;
use std::fmt::Write;

/// The page as an SVG document.
pub fn svg(page: &Page) -> String {
    let (w, h) = (num(page.size.x), num(page.size.y));
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">"
    );
    for m in &page.marks {
        mark(&mut out, m);
    }
    out.push_str("</svg>\n");
    out
}

/// The shortest decimal that reads back to `x`, without an exponent; 0 for -0.
pub fn num(x: f64) -> String {
    if x == 0.0 { "0".into() } else { format!("{x}") }
}

fn pt(p: Point2) -> String {
    format!("{} {}", num(p.x), num(p.y))
}

fn mark(out: &mut String, m: &Mark) {
    let _ = match &m.ink {
        Ink::Stroke { path, width, dash } => {
            let s = stroke(m.colour, *width, dash);
            match path.circle() {
                Some(c) => {
                    let (at, r) = (c.center(), num(c.radius()));
                    writeln!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{r}\" {s}/>", num(at.x), num(at.y))
                }
                None => writeln!(out, "<path d=\"{}\" {s}/>", d(path)),
            }
        }
        Ink::Segments { segs, width } => {
            let d: Vec<String> = segs.iter().map(|[a, b]| format!("M{} L{}", pt(*a), pt(*b))).collect();
            writeln!(out, "<path d=\"{}\" {}/>", d.join(" "), stroke(m.colour, *width, &[]))
        }
        Ink::Fill { rings, even_odd } => {
            let ring = |r: &Vec<Point2>| {
                let mut d = String::new();
                for (i, p) in r.iter().enumerate() {
                    let _ = write!(d, "{}{} ", if i == 0 { "M" } else { "L" }, pt(*p));
                }
                d + "Z"
            };
            let d: Vec<String> = rings.iter().map(ring).collect();
            let rule = if *even_odd { " fill-rule=\"evenodd\"" } else { "" };
            writeln!(out, "<path d=\"{}\" {}{rule}/>", d.join(" "), paint("fill", m.colour))
        }
        Ink::Dots { at, r } => {
            let r = num(*r);
            let _ = write!(out, "<g {}>", paint("fill", m.colour));
            for p in at {
                let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{r}\"/>", num(p.x), num(p.y));
            }
            writeln!(out, "</g>")
        }
    };
}

/// A path's data: segments as lines, arcs as arcs. In page numbers y runs down, so an arc whose angle grows in them
/// (`ccw`) is SVG's positive sweep; no piece passes a quarter turn, so none is the large one.
fn d(path: &Path) -> String {
    let mut d = format!("M{}", pt(path.start()));
    for c in path.curves() {
        let _ = match c {
            Curve::Arc(a) => {
                let (r, sweep, n) = (num(a.radius()), u8::from(a.ccw()), pieces(a));
                (1..=n).try_for_each(|k| write!(d, " A{r} {r} 0 0 {sweep} {}", pt(a.at(k as f64 / n as f64))))
            }
            Curve::Seg(s) => write!(d, " L{}", pt(s.b())),
            Curve::Circle(_) => Ok(()),
        };
    }
    if path.closed() {
        d.push_str(" Z");
    }
    d
}

/// How many equal pieces an arc is written in: each at most a quarter turn. A reader finds an arc's centre again from
/// its chord and radius, which goes badly near a half turn: a browser, reading in single precision, moved a 0.6 mm
/// semicircle's centre 1.5 µm off. Within a quarter turn the centre moves no more than half as far as the ends.
pub fn pieces(a: &Arc) -> usize {
    (a.sweep().abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0) as usize
}

/// A stroke's attributes: unfilled, round ends and joins, dashed when it has a pattern.
fn stroke(colour: Rgba, width: f64, dash: &[f64]) -> String {
    let mut s = format!("fill=\"none\" {} stroke-width=\"{}\"", paint("stroke", colour), num(width));
    s.push_str(" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    if !dash.is_empty() {
        let dash: Vec<String> = dash.iter().map(|&l| num(l)).collect();
        let _ = write!(s, " stroke-dasharray=\"{}\"", dash.join(" "));
    }
    s
}

/// A colour as `#rrggbb`, with its opacity to a thousandth (finer than its 255 steps) where it is not opaque.
fn paint(what: &str, c: Rgba) -> String {
    let (rgb, alpha) = (c.0 >> 8, c.0 & 0xff);
    let mut s = format!("{what}=\"#{rgb:06x}\"");
    if alpha != 0xff {
        let _ = write!(s, " {what}-opacity=\"{}\"", num((f64::from(alpha) / 255.0 * 1000.0).round() / 1000.0));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::num;

    #[test]
    fn numbers_are_the_shortest_that_read_back_with_no_exponent_and_no_minus_zero() {
        for (x, text) in [
            (-0.0, "0"),
            (1e-7, "0.0000001"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e21, "1000000000000000000000"),
            (-2.5, "-2.5"),
        ] {
            assert_eq!(num(x), text);
            assert_eq!(text.parse::<f64>().map(f64::to_bits), Ok((x + 0.0).to_bits()), "{text} reads back");
        }
    }
}
