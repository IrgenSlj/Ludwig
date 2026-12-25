//! A grid that was exploded, whole again (G10): the group of its pieces has its id, and it is still in the project, deleted. Its
//! pieces were laid in the order of its lines ([`super::explode`]), so each line is read from its own piece, moved or not.

use crate::cut::placed_path;
use crate::refs::TOL;
use ludwig_book::edit::Edit;
use ludwig_book::grid::{Grid, GridDef, GridLine, Row};
use ludwig_book::model::{Anchor, Body, Book, Item, ItemId, Sheet};
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::tool::Cx;

/// What a line's piece says of it.
enum Told {
    /// It stands there in its row.
    At(f64),
    /// It is no straight line along its row any more.
    Astray,
    Gone,
}

pub(crate) fn again(cx: &mut Cx, sheet: &Sheet, items: &[ItemId]) -> Option<(Vec<Edit>, String)> {
    let of = |i: &Item| items.iter().any(|id| id.0 == i.meta.id);
    let gone = || cx.book.grids.iter().filter(|g| g.meta.deleted);
    let tied = |g: &&Grid| sheet.live().any(|i| of(i) && is_of(i, g));
    // Out of their group, the pieces are of the grid that most of its lines still stand as in.
    let was = gone().find(tied).or_else(|| {
        let still = |g: &Grid| {
            let pieces = pieces(cx.book, sheet, g)?;
            let lines = lines(&g.def).into_iter().zip(pieces.chunks(3));
            let same = lines.filter(|((row, line), three)| stands(&g.def, *row, line, sheet, three[0])).count();
            pieces.iter().any(|i| of(i)).then_some(same)
        };
        gone().filter_map(|g| Some((still(g)?, g))).max_by_key(|(same, _)| *same).map(|(_, g)| g)
    })?;
    Some(whole(cx, was))
}

/// The one of that name that went last.
pub(crate) fn named(cx: &mut Cx, name: &str) -> Result<(Vec<Edit>, String), String> {
    let of = |g: &&Grid| g.meta.deleted && g.def.name.eq_ignore_ascii_case(name.trim());
    let was = cx.book.grids.iter().rfind(of).ok_or_else(|| format!("no grid called {name} was deleted"))?;
    Ok(whole(cx, was))
}

fn is_of(item: &Item, was: &Grid) -> bool {
    item.tied.as_ref().is_some_and(|g| g.0 == was.meta.id)
}

fn lines(def: &GridDef) -> Vec<(Row, &GridLine)> {
    [Row::Across, Row::Up].into_iter().flat_map(|r| def.row(r).iter().map(move |l| (r, l))).collect()
}

/// Its pieces on a plan, those that were deleted since too: a line, a circle and a name for each of its lines, whose ids run
/// on as they were made. So they are known in a group and out of it. `None` where half its names are not there.
fn pieces<'a>(book: &Book, sheet: &'a Sheet, was: &Grid) -> Option<Vec<&'a Item>> {
    let lines = lines(&was.def);
    if lines.is_empty() {
        return None;
    }
    let mut all: Vec<(&str, u64, &Item)> = (sheet.items.iter())
        .filter_map(|i| i.meta.id.rsplit_once('-').and_then(|(by, n)| Some((by, n.parse().ok()?, i))))
        .collect();
    ludwig_math::sorted::sort_by(&mut all, |a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let run = all.windows(3 * lines.len()).find(|run| {
        let ((by, first, _), (to, last, _)) = (run[0], run[run.len() - 1]);
        let note = |n: usize| if let Body::Note(note) = &run[3 * n + 2].2.body { &*note.text } else { "" };
        let kinds = |three: &[(&str, u64, &Item)]| {
            matches!(
                (&three[0].2.body, &three[1].2.body, &three[2].2.body),
                (Body::Path(_), Body::Path(_), Body::Note(_))
            )
        };
        // Those of another grid that was exploded have its group.
        let other = |i: &Item| !is_of(i, was) && book.grids.iter().any(|g| is_of(i, g));
        by == to
            && last - first + 1 == run.len() as u64
            && run.chunks(3).all(kinds)
            && !run.iter().any(|(.., i)| other(i))
            && 2 * lines.iter().enumerate().filter(|(n, (_, line))| note(*n) == line.name).count() >= lines.len()
    })?;
    Some(run.iter().map(|(.., i)| *i).collect())
}

fn told(def: &GridDef, row: Row, sheet: &Sheet, piece: &Item) -> Told {
    let (Body::Path(p), Anchor::View { frame, .. }) = (&piece.body, &sheet.head.anchor) else { return Told::Astray };
    if piece.meta.deleted {
        return Told::Gone;
    }
    let Ok(path) = placed_path(piece, &p.path) else { return Told::Astray };
    let [Curve::Seg(s)] = path.curves() else { return Told::Astray };
    let [Some(a), Some(b)] = [s.a(), s.b()].map(|p| frame.to_world(p).map(|p| def.places(p))) else {
        return Told::Astray;
    };
    let across = usize::from(row == Row::Up);
    if (a[across] - b[across]).abs() <= TOL.mm() { Told::At(a[across]) } else { Told::Astray }
}

/// Whether a piece is the line of the grid where it stood.
fn stands(def: &GridDef, row: Row, line: &GridLine, sheet: &Sheet, piece: &Item) -> bool {
    matches!(told(def, row, sheet, piece), Told::At(at) if (at - line.place).abs() <= TOL.mm())
}

fn whole(cx: &mut Cx, was: &Grid) -> (Vec<Edit>, String) {
    let (book, lines) = (cx.book, lines(&was.def));
    // The sheet in hand is asked first; another tells only of what lies there as it did on this one.
    let sheets = || book.sheets.iter().filter(|s| !s.head.meta.deleted);
    let (here, rest): (Vec<_>, Vec<_>) = sheets().partition(|s| s.id() == *cx.sheet);
    let plan = |s: &&&Sheet| matches!(&s.head.anchor, Anchor::View { frame, .. } if frame.is_plan());
    let plans: Vec<(&Sheet, Vec<&Item>)> =
        here.iter().chain(&rest).filter(plan).filter_map(|s| Some((*s, pieces(book, s, was)?))).collect();
    let (mut def, mut said, mut stay) = (was.def.clone(), Vec::new(), Vec::new());
    for (n, (row, line)) in lines.iter().enumerate() {
        for (sheet, pieces) in &plans {
            if let Item { body: Body::Note(note), meta, .. } = pieces[3 * n + 2]
                && !meta.deleted
                && note.text != line.name
                && !note.text.trim().is_empty()
                && def.line(&note.text).is_none()
            {
                said.push(format!("{} is {} now", line.name, note.text.trim()));
                def.change(line.key, |l| l.name = note.text.trim().into());
            }
            let piece = pieces[3 * n];
            // A line that was cut in two is there as long as one of the two is.
            let left = || sheet.live().any(|i| is_of(i, was) && stands(&was.def, *row, line, sheet, i));
            match told(&was.def, *row, sheet, piece) {
                _ if stands(&was.def, *row, line, sheet, piece) || left() => continue,
                Told::At(at) => {
                    let [from, to] = [line.place, at].map(|mm| mm.round() as i64);
                    said.push(format!("{} went from {from} to {to}", line.name));
                    def.change(line.key, |l| l.place = at);
                }
                Told::Gone => {
                    said.push(format!("{} is left out, as its line was deleted", line.name));
                    def.remove(line.key);
                }
                Told::Astray => {
                    said.push(format!("{} is where it was, and what became of its line stays", line.name));
                    stay.push(&piece.meta.id);
                }
            }
            break;
        }
    }
    // Nothing is left of it: it is the grid as it was.
    if def.across.is_empty() && def.up.is_empty() {
        (def, said) = (was.def.clone(), Vec::new());
    }
    let mut edits = Vec::new();
    for sheet in sheets() {
        // Out of the group they go from the sheet in hand alone: on another nothing shows whose they are.
        let own = plans.iter().find(|(s, _)| s.id() == sheet.id() && s.id() == *cx.sheet).map(|(_, p)| p);
        let own = |i: &Item| own.is_some_and(|all| all.iter().any(|p| p.meta.id == i.meta.id));
        let goes = sheet.live().filter(|i| (is_of(i, was) || own(i)) && !stay.contains(&&i.meta.id));
        edits.extend(goes.map(|i| Edit::Delete { sheet: sheet.id(), id: ItemId(i.meta.id.clone()) }));
    }
    if book.grid_named(&def.name, None).is_some() {
        def.name = book.next_grid_name();
    }
    said.insert(0, format!("{} is whole again", def.name));
    edits.extend(super::first(cx, def));
    (edits, said.join("; "))
}
