//! How far the grid's lines go: past what is built, so that no name stands under a roof or on a terrace (V477).

use super::look::{HEIGHT, PAST};
use super::shown::{ALONE, RADIUS};
use super::{GridDef, GridLine, Row};
use crate::model::Book;
use crate::part::Part;
use crate::places::Pose;
use crate::{Vec3, extent};
use ludwig_math::sorted;

/// From where to where, across the grid and up it, from its corner.
type Field = [[f64; 2]; 2];

/// Where the lines of a grid end, for 1:`n`. Those across end below and above, those up left and right.
pub(super) struct Ends {
    field: Field,
    /// How far past that they go: on the left and right, then below and above.
    past: [[f64; 2]; 2],
}

impl Ends {
    /// On a drawing, where a line has its name over it or to its left; or on the `ground`, where either end may have it.
    pub(super) fn of(book: &Book, def: &GridDef, n: f64, ground: bool) -> Self {
        let lines = lines(def);
        let usual = |far: f64| {
            let plain = if ground && def.look.past.is_none() { far } else { far * 0.5 };
            [[far, plain], [plain, far]]
        };
        if let Some(past) = def.look.past {
            return Self { field: lines, past: usual(past * n) };
        }
        let past = def
            .look
            .clear
            .map_or_else(|| usual(PAST * n), |[left, right, below, above]| [[left, right], [below, above]]);
        let name = 2.0 * RADIUS * def.look.names.unwrap_or(HEIGHT) / HEIGHT;
        Self { field: built(book, def, lines, (PAST + name) * n), past }
    }

    /// From where to where the lines of the row go.
    pub(super) fn of_row(&self, row: Row) -> [f64; 2] {
        let i = usize::from(row == Row::Across);
        let ([low, high], [before, after]) = (self.field[i], self.past[i]);
        [low - before, high + after]
    }
}

/// From the first line to the last, both ways.
pub(super) fn lines(def: &GridDef) -> Field {
    let of = |row: &[GridLine]| match row {
        [] => [0.0, ALONE],
        [one] => [one.place - ALONE / 2.0, one.place + ALONE / 2.0],
        [first, .., last] => [first.place, last.place],
    };
    [of(&def.across), of(&def.up)]
}

/// The field with all that is seen and stands in it, or so near to it that a name would stand on it. What lies farther off,
/// as another house, makes no line longer.
fn built(book: &Book, def: &GridDef, mut field: Field, near: f64) -> Field {
    let mut rest = boxes(book, def);
    loop {
        let before = rest.len();
        rest.retain(|its| {
            let beside = (0..2).any(|i| its[i][0] > field[i][1] + near || its[i][1] < field[i][0] - near);
            if !beside {
                field = [0, 1].map(|i| [field[i][0].min(its[i][0]), field[i][1].max(its[i][1])]);
            }
            beside
        });
        if rest.len() == before {
            return field;
        }
    }
}

/// How far each solid that is seen reaches across the grid and up it, at each of its places.
pub(super) fn boxes(book: &Book, def: &GridDef) -> Vec<Field> {
    let live = || book.parts.iter().filter(|p| !p.meta.deleted);
    let mut used: Vec<&str> = live().flat_map(|p| p.def.used()).map(|id| &*id.0).collect();
    sorted::sort_by(&mut used, |a, b| a.cmp(b));
    let (ways, mut out) = ([def.way(Row::Up), def.way(Row::Across)], Vec::new());
    let corner = Vec3::new(def.corner.x, def.corner.y, 0.0);
    for part in live().filter(|p| used.binary_search(&&*p.meta.id).is_err()) {
        // Most places of a solid are only moved, and then it reaches as far from there.
        let mut turned: Option<(Pose, Field)> = None;
        for place in part.def.places.iter().filter(|place| !part.hidden(book, place)) {
            let Some((at, u, v, z)) = place.pose.axes() else { continue };
            let same = |was: &Pose| was.axes().is_some_and(|(_, a, b, c)| (a, b, c) == (u, v, z));
            let own = match turned.filter(|(was, _)| same(was)) {
                Some((_, own)) => own,
                None => {
                    let Some(own) = reaches(book, part, place.pose, ways) else { continue };
                    turned = Some((place.pose, own));
                    own
                }
            };
            let off = ways.map(|way| (at.to_vec() - corner).dot(way));
            out.push([0, 1].map(|i| own[i].map(|n| n + off[i])));
        }
    }
    out
}

/// From where to where a solid reaches both ways, from the origin of its place.
fn reaches(book: &Book, part: &Part, at: Pose, ways: [Vec3; 2]) -> Option<Field> {
    let (origin, ..) = at.axes()?;
    let of = |way: Vec3| Some(extent::around(book, part, at, way)?.map(|n| n - origin.to_vec().dot(way)));
    Some([of(ways[0])?, of(ways[1])?])
}
