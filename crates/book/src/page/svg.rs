//! A page saved as SVG (M14, 14.2). The root is sized in mm and its view box counts the same mm, so one user unit
//! is one paper mm: a reader that knows millimetres draws the page at true size, and none has to guess a pixel's.
//! An arc is arcs about its own centre, its turn in the flags; a circle is a circle. Numbers are the shortest
//! decimals that read back to the same bits, with no exponent and no -0, so the bytes are the same on every platform.
//! The lettering is strokes, so no font is needed. Each mark is one element on one line, in paint order.

use super::pack::{letters, png};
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
    for (i, m) in page.marks.iter().enumerate() {
        mark(&mut out, i, m);
    }
    out.push_str("</svg>\n");
    out
}

/// The shortest decimal that reads back to `x`, without an exponent; 0 for -0. The digits are the book's own (the
/// JSON writer's), laid out here in full, so the pad's module links no second float printer.
pub fn num(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return "0".into();
    }
    let mut buffer = zmij::Buffer::new();
    let text = buffer.format_finite(x.abs());
    let (mantissa, exp) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let exp: i32 = exp.trim_start_matches('+').parse().unwrap_or(0);
    let (whole, part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{part}");
    // `point`: how many of the digits stand before the decimal point, once leading zeros are gone.
    let lead = digits.len() - digits.trim_start_matches('0').len();
    let digits = digits.trim_matches('0');
    let point = whole.len() as i32 + exp - lead as i32;
    let mut out = String::from(if x < 0.0 { "-" } else { "" });
    match usize::try_from(point) {
        Err(_) | Ok(0) => {
            out.push_str("0.");
            (0..-point).for_each(|_| out.push('0'));
            out.push_str(digits);
        }
        Ok(n) if n >= digits.len() => {
            out.push_str(digits);
            (digits.len()..n).for_each(|_| out.push('0'));
        }
        Ok(n) => {
            // By bytes, not a slice: a slice's panic path would link the Unicode tables into the pad's module.
            out.extend(digits.bytes().take(n).map(char::from));
            out.push('.');
            out.extend(digits.bytes().skip(n).map(char::from));
        }
    }
    out
}

fn pt(p: Point2) -> String {
    format!("{} {}", num(p.x), num(p.y))
}

/// A closed ring's path data.
fn ring(r: &[Point2]) -> String {
    let mut d = String::new();
    for (i, p) in r.iter().enumerate() {
        let _ = write!(d, "{}{} ", if i == 0 { "M" } else { "L" }, pt(*p));
    }
    d + "Z"
}

/// The `i`th mark of its page, which names what it clips by that number.
fn mark(out: &mut String, i: usize, m: &Mark) {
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
            let d: Vec<String> = rings.iter().map(|r| ring(r)).collect();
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
        Ink::Picture(p) => {
            let (opacity, of) = (opacity(m.colour.0 & 0xff), letters(&png(p.wide, &p.cells)));
            writeln!(
                out,
                "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" opacity=\"{}\" preserveAspectRatio=\"none\" href=\"data:image/png;base64,{of}\"/>",
                num(p.at.x),
                num(p.at.y),
                num(p.size.x),
                num(p.size.y),
                num(opacity)
            )
        }
        Ink::Press(true) => writeln!(out, "<g style=\"mix-blend-mode:multiply\">"),
        Ink::Press(false) => writeln!(out, "</g>"),
        Ink::Clip(r) if r.is_empty() => writeln!(out, "</g>"),
        Ink::Clip(r) => {
            writeln!(out, "<clipPath id=\"c{i}\"><path d=\"{}\"/></clipPath><g clip-path=\"url(#c{i})\">", ring(r))
        }
    };
}

/// A path's data: segments as lines, arcs as arcs, free curves as cubics. In page numbers y runs down, so an arc whose angle grows in them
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
            Curve::Free(f) => {
                f.cubics().into_iter().try_for_each(|[a, b, to]| write!(d, " C{} {} {}", pt(a), pt(b), pt(to)))
            }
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
        let _ = write!(s, " {what}-opacity=\"{}\"", num(opacity(alpha)));
    }
    s
}

/// An alpha of 0 to 255 as an opacity, to a thousandth: finer than its steps, so it reads back to the same alpha.
pub(super) fn opacity(alpha: u32) -> f64 {
    (f64::from(alpha) / 255.0 * 1000.0).round() / 1000.0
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

    /// Rust's own printer gives the shortest round-trip decimal in full, never with an exponent: ours is as short,
    /// reads back to the same bits and has no exponent, from the smallest subnormal to the largest number. On an exact
    /// tie the two may round the last digit differently (1658206780088562.25: .2 or .3); both read back.
    #[test]
    fn numbers_are_as_short_as_the_standard_printer_across_the_whole_range() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let edges =
            [5e-324, f64::MIN_POSITIVE, f64::MAX, f64::EPSILON, 1.0, 10.0, 0.1, 123_456.789, 1e15, 1e16, 9.5e-5];
        let tens = (-323..=308).map(|e| format!("1e{e}").parse::<f64>().unwrap());
        let bits: Vec<u64> = (0..150_000).map(|_| next()).collect();
        let random = bits[..100_000].iter().map(|&b| f64::from_bits(b)).filter(|x| x.is_finite() && *x != 0.0);
        let near = bits[100_000..].iter().map(|&b| (b % 4_000_000) as f64 / 64.0 - 31_250.0).filter(|x| *x != 0.0);
        for x in edges.into_iter().chain(tens).chain(random).chain(near) {
            for x in [x, -x] {
                let (ours, std) = (num(x), format!("{x}"));
                assert_eq!(ours.parse::<f64>().map(f64::to_bits), Ok(x.to_bits()), "{ours} reads back");
                assert!(ours.len() == std.len() && !ours.contains('e'), "{ours} against {std}");
            }
        }
    }
}
