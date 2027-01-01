//! The light on the paint: it comes from where the sheet's sun stands, and flat paint is as bright under any.

use ludwig_paint::grain::Grain;
use ludwig_paint::light::Light;
use ludwig_paint::run::{Mark, Run};
use ludwig_paint::stick::{Kind, Stick, Touch};

const H: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// How bright the cells of a stroke along x are, from the lowest row up.
fn cells(kind: Kind, light: [f32; 3]) -> Vec<f64> {
    let touch = |i: i32| Touch { x: 5.0 + f64::from(i), y: 20.0, press: 0.6, ..Touch::default() };
    let stick = Stick { kind, width: 8.0, colour: [150, 120, 90], worth: 1.0 };
    let mut run = Run::new(Grain::ROUGH);
    run.show(0, &[Mark { stick, ways: vec![(0..30).map(touch).collect()], spares: Vec::new() }]);
    run.lit(Light::from(light));
    let pictures: Vec<_> = (1..4).flat_map(|i| [2].map(|j| run.surface().picture((i, j)))).collect();
    let row = |y: usize| pictures.iter().flat_map(move |p| p[y * 256..][..256].chunks(4).map(|c| f64::from(c[1])));
    (22..42).flat_map(row).collect()
}

/// The same, a number a row.
fn rows(kind: Kind, light: [f32; 3]) -> Vec<f64> {
    cells(kind, light).chunks(192).map(|row| row.iter().sum::<f64>() / 192.0).collect()
}

/// How two rows of numbers go together: 1 where they are the same, -1 where one is the other upside down.
fn alike(a: &[f64], b: &[f64]) -> f64 {
    let off = |v: &[f64]| {
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        v.iter().map(|v| v - mean).collect::<Vec<_>>()
    };
    let (a, b) = (off(a), off(b));
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    dot(&a, &b) / (dot(&a, &a) * dot(&b, &b)).sqrt()
}

#[test]
fn from_the_other_side_the_light_sides_are_dark() {
    for kind in [Kind::Oil, Kind::Chalk] {
        // Against how they are under a light from straight above, which favours no side.
        let even = cells(kind, [0.0, 0.0, 1.0]);
        let [above, below] = [[0.0, H, H], [0.0, -H, H]]
            .map(|l| cells(kind, l).iter().zip(&even).map(|(lit, even)| lit - even).collect::<Vec<_>>());
        assert!(alike(&above, &below) < -0.5, "{kind:?} {}", alike(&above, &below));
    }
}

#[test]
fn a_low_sun_shows_furrows_more_and_a_high_one_less() {
    let spread = |light| {
        let rows = rows(Kind::Oil, light);
        let mean = rows.iter().sum::<f64>() / rows.len() as f64;
        (rows.iter().map(|v| (v - mean).abs()).sum::<f64>() / rows.len() as f64, mean)
    };
    let at = |degrees: f32| spread([0.0, degrees.to_radians().cos(), degrees.to_radians().sin()]);
    let [low, usual, high] = [20.0, 45.0, 75.0].map(at);
    assert!(low.0 > 1.05 * usual.0 && usual.0 > 1.5 * high.0, "{low:?} {usual:?} {high:?}");
    assert!([low, high].iter().all(|v| (v.1 - usual.1).abs() < 0.15 * usual.1), "{low:?} {usual:?} {high:?}");
}

#[test]
fn what_is_no_light_is_the_usual_one() {
    for odd in [[0.0; 3], [f32::NAN; 3], [0.0, 0.6, -0.8], [3.0, 0.0, 4.0]] {
        assert_eq!(Light::from(odd), Light::default());
    }
    assert_eq!(Light::from([-0.5, 0.5, H]), Light::default());
}

/// Another light has all of it drawn again, and the same one nothing.
#[test]
fn a_run_says_what_looks_otherwise_in_another_light() {
    let mut run = Run::new(Grain::FINE);
    let stick = Stick { kind: Kind::Chalk, width: 6.0, colour: [200; 3], worth: 1.0 };
    run.show(
        0,
        &[Mark {
            stick,
            ways: vec![vec![Touch { x: 20.0, y: 20.0, press: 1.0, ..Touch::default() }]],
            spares: Vec::new(),
        }],
    );
    assert!(run.lit(Light::default()).is_empty());
    assert_eq!(run.lit(Light::from([0.0, H, H])), run.surface().places().collect::<Vec<_>>());
    assert!(run.lit(Light::from([0.0, H, H])).is_empty());
    // It stays when the strokes are laid again.
    run.show(0, &[]);
    assert!(run.lit(Light::from([0.0, H, H])).is_empty());
}
