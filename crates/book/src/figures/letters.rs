//! A text in the hand's font, in 3D. The fonts are the page's; here its letters are those of our lettering, each line set where the
//! page sets it and drawn together to the width that it has there.

use super::{noded, round};
use crate::Point2;
use crate::model::{BASELINE, CAPITAL, NOTE_LINE, Place};
use ludwig_math::vec::Dir2;
use ludwig_plane::letter::{self, Anchor};

/// The strokes of `text`, in the frame and the box that [`crate::paint::Geom::Text`] gives; the box alone where the lettering lacks one
/// of its characters.
pub(super) fn strokes(
    [at, along, down]: [Point2; 3],
    corners: &[Point2; 4],
    text: &str,
    put: &mut impl FnMut([Point2; 2]),
) {
    let (along, down) = (along - at, down - at);
    let em = along.length();
    let set = |(i, line)| {
        let base = Point2::new(0.0, -(i as f64 * NOTE_LINE + BASELINE) * em);
        letter::set(line, CAPITAL * em, base, Dir2::X, Anchor::Start).ok()
    };
    let Some(lines) = text.split('\n').enumerate().map(set).collect::<Option<Vec<_>>>() else {
        return round(corners, put);
    };
    let (x, y) = (along * (1.0 / em), down * (-1.0 / em));
    let margin = (at - corners[0]).dot(x);
    let room = (corners[1] - corners[0]).dot(x) - 2.0 * margin;
    let widest = lines.iter().map(|line| line.width).fold(0.0, f64::max);
    let narrow = if widest > room && room > 0.0 { room / widest } else { 1.0 };
    let onto = |p: Point2| at + x * (p.x * narrow) + y * p.y;
    for path in lines.iter().flat_map(|line| &line.paths) {
        noded(path, Place::IDENTITY, 0.0).windows(2).for_each(|two| put([onto(two[0].at), onto(two[1].at)]));
    }
}
