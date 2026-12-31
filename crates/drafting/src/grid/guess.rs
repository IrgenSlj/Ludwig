//! A grid guessed from plain lines that never were one (V402): those that are chosen and run square to each other are its lines,
//! wherever they stand. A short text at the end of a line is its name, and a circle round that goes with it. It comes last of what
//! Restore asks, so a thing that is known is never guessed.

use crate::cut::placed_path;
use crate::refs::TOL;
use ludwig_book::edit::Edit;
use ludwig_book::grid::{GridDef, MOST, Row};
use ludwig_book::hit::innermost;
use ludwig_book::model::{Anchor, Body, Item, ItemId, Sheet};
use ludwig_book::{Point2, Point3};
use ludwig_math::tol::RESOLUTION;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::tool::Cx;

/// The longest text that can be the name of a line, in characters.
const NAME: usize = 4;

/// A line of the grid to be, as it is drawn.
struct Drawn {
    ids: Vec<ItemId>,
    ends: [Point2; 2],
    name: Option<String>,
}

pub(crate) fn again(cx: &mut Cx, sheet: &Sheet, items: &[ItemId]) -> Option<(Vec<Edit>, String)> {
    let Anchor::View { frame, .. } = &sheet.head.anchor else { return None };
    if !frame.is_plan() {
        return None;
    }
    let world = |p| frame.to_world(p).map(|p| Point2::new(p.x, p.y));
    let chosen: Vec<&Item> = items.iter().filter_map(|id| sheet.item(id)).filter(|i| !i.meta.deleted).collect();
    let mut lines: Vec<Drawn> = chosen
        .iter()
        .filter_map(|item| {
            let [a, b] = straight(item)?;
            Some(Drawn { ids: vec![ItemId(item.meta.id.clone())], ends: [world(a)?, world(b)?], name: None })
        })
        .collect();
    let long = |l: &Drawn| l.ends[0].distance(l.ends[1]);
    let first = lines.iter().max_by(|a, b| long(a).total_cmp(&long(b)))?;
    // The turn of the grid lies between -45 and 45 degrees, so that lines that go up the drawing stand across.
    let along = first.ends[1] - first.ends[0];
    let turned = ludwig_math::num::atan2(along.y, along.x).to_degrees();
    let mut def = super::next(cx.book, first.ends[0], turned - 90.0 * (turned / 90.0).round());
    let row = |def: &GridDef, l: &Drawn| {
        let [a, b] = l.ends.map(|p| def.places(Point3::new(p.x, p.y, 0.0)));
        let same = |n: usize| (a[n] - b[n]).abs() <= TOL.mm();
        let row = if same(0) { Row::Across } else { Row::Up };
        let at = a[usize::from(row == Row::Up)];
        (same(0) != same(1)).then(|| (row, if (at - at.round()).abs() <= RESOLUTION { at.round() } else { at }))
    };
    let all = lines.len();
    lines.retain(|l| row(&def, l).is_some());
    let left = all - lines.len();
    if !(3..=MOST).contains(&lines.len()) {
        return None;
    }
    named(&mut lines, &chosen, world);
    // Its corner is its first line across and its first one up.
    let least = |r: Row| {
        lines.iter().filter_map(|l| row(&def, l)).filter(|(of, _)| *of == r).map(|(_, at)| at).min_by(f64::total_cmp)
    };
    def.corner = def.point([least(Row::Across).unwrap_or(0.0), least(Row::Up).unwrap_or(0.0)]);
    let mut gone = Vec::new();
    let mut laid: Vec<(Row, f64, Option<String>)> = Vec::new();
    for line in lines {
        let Some((row, at)) = row(&def, &line) else { continue };
        gone.extend(line.ids);
        // One that lies on another is that line.
        match laid.iter_mut().find(|(r, was, _)| *r == row && (at - was).abs() <= TOL.mm()) {
            Some((.., name)) => *name = name.take().or(line.name),
            None => laid.push((row, at, line.name)),
        }
    }
    ludwig_math::sorted::sort_by(&mut laid, |a, b| a.1.total_cmp(&b.1));
    for (row, at, name) in laid.iter().filter(|(.., name)| name.is_some()) {
        if let Some(name) = name.as_ref().filter(|name| def.line(name).is_none()) {
            def.add(*row, name, *at);
        }
    }
    // The others by where they stand in their row.
    for row in [Row::Across, Row::Up] {
        for (n, (_, at, _)) in laid.iter().filter(|(r, ..)| *r == row).enumerate() {
            if !def.row(row).iter().any(|l| (l.place - at).abs() <= TOL.mm()) {
                def.add_nth(row, n, *at);
            }
        }
    }
    let steps = |row: Row| {
        let lines = def.row(row);
        let steps: Vec<String> =
            lines.windows(2).map(|two| format!("{}", (two[1].place - two[0].place).round() as i64)).collect();
        if steps.is_empty() { "one line".into() } else { steps.join(" ") }
    };
    let mut said = format!("{} is guessed from {} lines", def.name, lines_of(&def));
    for (r, word) in [(Row::Across, "across"), (Row::Up, "up")] {
        if !def.row(r).is_empty() {
            said += &format!(", {word} {}", steps(r));
        }
    }
    if left > 0 {
        said += &format!("; {left} that run otherwise stay");
    }
    let mut edits: Vec<Edit> = gone.into_iter().map(|id| Edit::Delete { sheet: sheet.id(), id }).collect();
    edits.extend(super::first(cx, def));
    Some((edits, said))
}

fn lines_of(def: &GridDef) -> usize {
    def.across.len() + def.up.len()
}

/// The ends of an item that is one straight line, on its drawing.
fn straight(item: &Item) -> Option<[Point2; 2]> {
    let Body::Path(p) = &item.body else { return None };
    let path = placed_path(item, &p.path).ok()?;
    let [Curve::Seg(s)] = path.curves() else { return None };
    Some([s.a(), s.b()])
}

/// Gives each short text to the line whose end is nearest to it, no farther than a quarter of that line, and with it the circle
/// it stands in.
fn named(lines: &mut [Drawn], chosen: &[&Item], world: impl Fn(Point2) -> Option<Point2>) {
    for item in chosen {
        let Body::Note(note) = &item.body else { continue };
        let text = note.text.trim();
        if text.is_empty() || text.chars().count() > NAME {
            continue;
        }
        let middle = Point2::new(note.at.x + note.extent.x / 2.0, note.at.y - note.extent.y / 2.0);
        let middle = item.place.apply(middle);
        let Some(at) = world(middle) else { continue };
        let far = |l: &Drawn| l.ends[0].distance(at).min(l.ends[1].distance(at));
        let near = lines.iter_mut().filter(|l| l.name.is_none() && far(l) <= l.ends[0].distance(l.ends[1]) / 4.0);
        let Some(line) = near.min_by(|a, b| far(a).total_cmp(&far(b))) else { continue };
        line.name = Some(text.to_owned());
        line.ids.push(ItemId(item.meta.id.clone()));
        line.ids.extend(innermost(chosen.iter().copied(), middle).map(|i| ItemId(i.meta.id.clone())));
    }
}
