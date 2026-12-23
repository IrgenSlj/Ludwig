//! Tubes and strips of light (PLAN A3): the light on the wall against the sum it stands for, and what keeps a light.

use ludwig_book::Point2;
use ludwig_book::ground::on_dark;
use ludwig_book::json;
use ludwig_book::light::path;
use ludwig_book::light::{self, Light};
use ludwig_book::model::{Body, Line, Path, Place};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::{Colour, Pen};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path as Laid, Span};

fn tube(light: Light) -> (Pen, Path) {
    let to = Point2::new(100.0, 0.0);
    let laid = Laid::new(Point2::ORIGIN, &[Span::Line { to }], Tol::RESOLUTION).unwrap();
    (Pen { light: Some(light), colour: Some(Colour(0x20_30c0)), ..Pen::default() }, Path::new(laid, 1.0))
}

/// How much of the wall's own colour is gone at a distance from the middle of the tube.
fn lit(parts: &[Part], off: f64) -> f64 {
    let through = parts.iter().fold(1.0, |t, p| {
        let covers = matches!(&p.geom, Geom::Path { width, .. } if width / 2.0 >= off);
        if covers { t * (1.0 - f64::from(p.colour.0 & 0xff) / 255.0) } else { t }
    });
    1.0 - through
}

/// The light of a long tube at a height, summed over short pieces: each lights by the slant it is seen at.
fn summed(height: f64, off: f64) -> f64 {
    let piece = |i: i32| {
        let along = f64::from(i) * 0.01;
        height / (height * height + off * off + along * along).powf(1.5)
    };
    (-40_000..=40_000).map(piece).sum()
}

#[test]
fn the_wall_is_lit_as_the_sum_of_the_tube_says() {
    let (pen, body) = tube(Light::Neon);
    let parts = path(&body, pen, Place::IDENTITY);
    let halo = &parts[..light::BANDS];
    let Geom::Path { width, .. } = halo[0].geom else { panic!() };
    let reach = width / 2.0;
    let height = light::height(&body, pen);
    let (most, edge) = (summed(height, 0.0), summed(height, reach));
    let full = lit(halo, 0.0);
    for i in 1..20 {
        let off = reach * f64::from(i) / 20.0;
        let want = (summed(height, off) - edge) / (most - edge);
        assert!(
            (lit(halo, off) / full - want).abs() < 2.0 / light::BANDS as f64,
            "{off}: {} {want}",
            lit(halo, off) / full
        );
    }
}

#[test]
fn a_light_is_as_bright_on_a_dark_wall() {
    for light in Light::ALL {
        let (pen, body) = tube(light);
        let parts = path(&body, pen, Place::IDENTITY);
        assert_eq!(on_dark(&parts), parts, "{light:?}");
        let plain = path(&body, Pen { light: None, ..pen }, Place::IDENTITY);
        assert_eq!(plain.len(), 1);
        assert_ne!(on_dark(&plain), plain, "dark ink is shown light there");
    }
}

#[test]
fn lamps_stand_at_one_distance_and_both_ends_have_one() {
    let (pen, body) = tube(Light::Lamps);
    let parts = path(&body, pen, Place::IDENTITY);
    let Some(Geom::Dots { at, .. }) = parts.last().map(|p| &p.geom) else { panic!() };
    assert_eq!((at[0], at[at.len() - 1]), (Point2::ORIGIN, Point2::new(100.0, 0.0)));
    let step = at[0].distance(at[1]);
    assert!(at.len() > 3 && at.windows(2).all(|w| (w[0].distance(w[1]) - step).abs() < 1e-9));
}

#[test]
fn a_line_keeps_its_light_and_a_file_too() {
    let (pen, body) = tube(Light::Strip);
    assert_eq!(Body::Path(body).keeps(pen), pen);
    let vertices = vec![Point2::ORIGIN, Point2::new(9.0, 0.0), Point2::new(9.0, 9.0)];
    assert_eq!(Body::Line(Line { vertices, closed: true, scale: 1.0 }).keeps(pen), pen);
    let text = json::to_string(&pen);
    assert!(text.ends_with(r#","light":"strip"}"#), "{text}");
    assert_eq!(json::from_str::<Pen>(&text), Ok(pen));
    assert!(!json::to_string(&Pen::default()).contains("light"));
    // A pencil's stroke is ink, and stays it.
    let stroke = r#"{"kind":"stroke","pressure":"simulated","scale":1.0,"samples":[]}"#;
    let stroke: Body = json::from_str(stroke).unwrap();
    assert_eq!(stroke.keeps(pen).light, None);
}
