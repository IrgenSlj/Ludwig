//! The solids that a proposal makes, in the words of the line that a person says yes to.

use super::{count, short};
use ludwig_book::loft::Top;
use ludwig_book::model::{Definition, How, WHOLE_TURN};

/// `makes a solid, Slab, 200 mm deep with 1 hole, in 3 places`; many of one outline are told in one breath.
pub(super) fn made(parts: &[&Definition]) -> Vec<String> {
    let mut out = Vec::new();
    for group in parts.chunk_by(|a, b| (&a.of, &a.outline, &a.holes) == (&b.of, &b.outline, &b.holes)) {
        match group {
            [first, _, _, .., last] => out.push(together(group, first, last)),
            few => out.extend(few.iter().map(|part| one(part))),
        }
    }
    out
}

fn together(group: &[&Definition], first: &Definition, last: &Definition) -> String {
    let places = count(group.iter().map(|part| part.places.len()).sum(), "place");
    let called = if first.name == last.name { first.name.clone() } else { format!("{} to {}", first.name, last.name) };
    format!("makes {} solids, {called}, in {places}", group.len())
}

fn one(part: &Definition) -> String {
    let holes =
        if part.holes.is_empty() { String::new() } else { format!(" with {}", count(part.holes.len(), "hole")) };
    let places = count(part.places.len(), "place");
    format!("makes a solid, {}, {}{holes}, in {places}", part.name, body(&part.how))
}

/// How its outline becomes a body.
fn body(how: &How) -> String {
    match how {
        How::Depth(depth) => format!("{} mm deep", short(*depth)),
        How::Turn(turn) if turn.rise == 0.0 => {
            format!("turned {} degrees about a line", short(turn.degrees))
        }
        How::Turn(turn) => {
            let (degrees, rise) = (short(turn.degrees), short(turn.rise));
            format!("turned {degrees} degrees about a line and {rise} mm along it")
        }
        How::Along(along) if along.climb != 0.0 => {
            format!("carried along a path and {} mm up on the way", short(along.climb))
        }
        How::Along(_) => "carried along a path".into(),
        How::Pipe(pipe) => match pipe.coiled() {
            Some([radius, degrees, climb]) => {
                let (turns, radius) = (short(degrees.abs() / WHOLE_TURN), short(radius));
                format!("wound {turns} times round at a radius of {radius} mm, {} mm up", short(climb))
            }
            None => format!("along a way in space of {}", count(pipe.legs.len(), "leg")),
        },
        How::Loft(loft) => {
            let to = match loft.top {
                Top::Path { .. } => "to another outline".into(),
                Top::Point(_) => "to a point".into(),
                Top::Lean(by) => format!("its sides leaning {} degrees", short(by)),
            };
            format!("{} mm up {to}", short(loft.height))
        }
        How::Ground(ground) => format!("ground between {}", count(ground.heights.len(), "height")),
        How::Roof(roof) => match roof.sides.len() {
            0 => format!("a roof with every side at {} degrees", short(roof.slope)),
            n => format!("a roof at {} degrees, {} otherwise", short(roof.slope), count(n, "side")),
        },
    }
}
