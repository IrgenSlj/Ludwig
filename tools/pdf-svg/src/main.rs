//! Writes the first page of a PDF as SVG, its size in points: `pdf-svg IN.pdf OUT.svg`.

use hayro_svg::hayro_interpret::InterpreterSettings;
use hayro_svg::hayro_syntax::Pdf;
use hayro_svg::{RenderCache, SvgRenderSettings, convert};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("pdf-svg: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [from, to] = args.as_slice() else { return Err("usage: pdf-svg IN.pdf OUT.svg".into()) };
    let bytes = std::fs::read(from).map_err(|e| format!("reading {from:?}: {e}"))?;
    let pdf = Pdf::new(bytes).map_err(|e| format!("{from:?} does not read as a PDF: {e:?}"))?;
    let page = pdf.pages().first().ok_or("the PDF has no page")?;
    let svg = convert(page, &RenderCache::new(), &InterpreterSettings::default(), &SvgRenderSettings::default());
    // The reader writes the page's size in points but leaves the unit out, which an SVG reader takes for pixels.
    let (w, h) = page.render_dimensions();
    let (bare, points) = (format!("width=\"{w}\" height=\"{h}\""), format!("width=\"{w}pt\" height=\"{h}pt\""));
    if !svg.contains(&bare) {
        return Err(format!("the SVG does not state its size as {bare}"));
    }
    std::fs::write(to, svg.replacen(&bare, &points, 1)).map_err(|e| format!("writing {to:?}: {e}"))
}
