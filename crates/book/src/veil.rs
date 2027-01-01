//! What of a drawn line lies behind the solids, on a view that goes with them (2.41). The line stays whole: it is measured, trimmed and
//! saved as it was drawn. Only its drawing leaves out what lies behind, as 3D does, or breaks it where the view shows hidden lines, and a
//! hand reaches what is drawn.
//!
//! An engine says it, as only an engine has the solids: [`Veils`] sends it each line that is new or changed, or all of a view whose solids
//! are, and tells the items ([`crate::model::Item::veil`]). It follows from the book, so no file has it and no step of the history.

use crate::across;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::keyed::Keyed;
use crate::model::{Body, Book, Item, Line, Path, Place, Sheet, SheetId};
use crate::outline::{Node, line_radius, trace};
use crate::pen::Dash;
use crate::section;
use crate::{Point2, Vec2};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::parts::{Spot, cut};
use ludwig_plane::path::{self, Span};
use ludwig_plane::place::Motion;

const TOL: Tol = Tol::RESOLUTION;
/// How far a freehand line may run from the one that is asked about in its place, in its own half widths.
const LIKE: f64 = 0.25;

/// What of an item is not in sight. A place on it is counted in spans, or in the nodes of a freehand line: 2.5 is halfway along the third.
#[derive(Clone, Debug, PartialEq)]
pub struct Veil {
    /// The stretches that lie behind, in order and apart.
    pub away: Vec<[f64; 2]>,
    /// They are drawn broken, where the view shows what is hidden.
    pub broken: bool,
}

/// A line as it lies in a view, for an engine to look at.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub path: path::Path,
    /// How high it begins and ends over the plane of the view through 0,0,0. Only a path of one straight span does so at two heights.
    pub high: [f64; 2],
}

/// `{"line", "high"}`, the line as a book writes it.
impl ToJson for Laid {
    fn write(&self, out: &mut Out) {
        out.obj().field("line", &Body::Path(Path::new(self.path.clone(), 1.0))).field("high", &self.high);
    }
}

impl FromJson for Laid {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let Body::Path(line) = f.req("line")? else { return Err(Error::new("a line is a path").in_field("line")) };
        Ok(Self { path: line.path, high: f.req("high")? })
    }
}

/// The item as it is drawn: itself, or what the solids leave of it, what is hidden first. Each is an item of its own, so whoever draws or
/// reaches one does these.
pub fn shown(mut item: Item) -> Vec<Item> {
    let Some(veil) = item.veil.take() else { return vec![item] };
    let end = match &item.body {
        Body::Path(p) => p.path.spans().count() as f64,
        Body::Line(l) => (l.vertices.len() - usize::from(!l.closed)) as f64,
        // Its nodes are not counted here; what goes on past the last one ends there.
        _ => f64::MAX,
    };
    let mut seen = Vec::new();
    let mut from = 0.0;
    for &[a, b] in &veil.away {
        seen.push([from, a]);
        from = b;
    }
    seen.push([from, end]);
    seen.retain(|s| s[1] > s[0]);
    let hidden = if veil.broken { &veil.away[..] } else { &[] };
    let mut out = part(&item, hidden);
    for item in &mut out {
        if item.dash == Dash::Solid {
            item.dash = Dash::Dashed;
        }
    }
    out.extend(part(&item, &seen));
    out
}

/// The stretches of a line, each as an item, or as one where a line can say what is left of it.
fn part(item: &Item, kept: &[[f64; 2]]) -> Vec<Item> {
    if kept.is_empty() {
        return Vec::new();
    }
    let with = |body| Item { body, ..item.clone() };
    match &item.body {
        Body::Path(p) => {
            pieces(&p.path, kept).into_iter().map(|path| with(Body::Path(Path { path, ..p.clone() }))).collect()
        }
        Body::Line(l) => {
            let nodes: Vec<Point2> =
                l.vertices.iter().chain(l.closed.then(|| l.vertices.first()).flatten()).copied().collect();
            let run =
                |k: &[f64; 2]| with(Body::Line(Line { vertices: stretch(&nodes, *k), closed: false, scale: l.scale }));
            joined(kept, (nodes.len() - 1) as f64, l.closed)
                .iter()
                .map(|runs| {
                    let mut run = run(&runs[0]);
                    if let (Some(on), Body::Line(first)) = (runs.get(1), &mut run.body) {
                        first.vertices.extend(stretch(&nodes, *on).into_iter().skip(1));
                    }
                    run
                })
                .collect()
        }
        Body::Stroke(s) => {
            let was = if s.kept.is_empty() { vec![[0.0, f64::MAX]] } else { s.kept.clone() };
            let both = |a: &[f64; 2], b: &[f64; 2]| [a[0].max(b[0]), a[1].min(b[1])];
            let kept: Vec<[f64; 2]> =
                was.iter().flat_map(|a| kept.iter().map(move |b| both(a, b))).filter(|k| k[1] > k[0]).collect();
            if kept.is_empty() {
                return Vec::new();
            }
            let mut s = s.clone();
            s.kept = kept;
            vec![with(Body::Stroke(s))]
        }
        _ => vec![item.clone()],
    }
}

/// The stretches that are drawn in one go: on a closed line the last goes on with the first.
fn joined(kept: &[[f64; 2]], end: f64, closed: bool) -> Vec<Vec<[f64; 2]>> {
    let mut runs: Vec<Vec<[f64; 2]>> = kept.iter().map(|k| vec![*k]).collect();
    if closed && runs.len() > 1 && kept[0][0] == 0.0 && kept[kept.len() - 1][1] == end {
        let first = runs.remove(0);
        runs.last_mut().into_iter().for_each(|last| last.extend(&first));
    }
    runs
}

fn stretch(nodes: &[Point2], [from, to]: [f64; 2]) -> Vec<Point2> {
    let last = nodes.len() - 1;
    let at = |place: f64| {
        let i = (place as usize).min(last);
        let next = nodes[(i + 1).min(last)];
        nodes[i].lerp(next, place - i as f64)
    };
    let inner = (from as usize + 1..=last).filter(|i| (*i as f64) < to).map(|i| nodes[i]);
    std::iter::once(at(from)).chain(inner).chain([at(to)]).collect()
}

fn pieces(of: &path::Path, kept: &[[f64; 2]]) -> Vec<path::Path> {
    // By its spans: a circle has two, and a cut by those is as good.
    let spans: Vec<Span> = of.spans().collect();
    let whole = path::Path::new(of.start(), &spans, TOL).unwrap_or_else(|_| of.clone());
    let spot = |place: &f64| Spot { span: (*place as usize).min(spans.len() - 1), t: place.fract() };
    let spots: Vec<Spot> = kept.iter().flatten().filter(|p| p.fract() > 0.0).map(spot).collect();
    let Ok(made) = cut(&whole, &spots, TOL) else { return vec![of.clone()] };
    let middle = |p: &ludwig_plane::parts::Piece| p.span as f64 + 0.5 * (p.from + p.till);
    let of_run = |k: &[f64; 2]| {
        made.pieces.iter().filter(|p| k[0] < middle(p) && middle(p) < k[1]).map(|p| p.curve).collect::<Vec<_>>()
    };
    let runs = joined(kept, spans.len() as f64, whole.closed());
    let runs = runs.iter().map(|runs| runs.iter().flat_map(of_run).collect::<Vec<_>>());
    runs.filter_map(|curves| {
        let start = curves.first()?.ends()?.0;
        path::Path::new(start, &curves.iter().map(Span::of).collect::<Vec<_>>(), TOL).ok()
    })
    .collect()
}

/// A line that is asked about, and which place on the item each of its corners is.
struct Ask {
    laid: Laid,
    places: Vec<f64>,
}

impl Ask {
    /// The stretches of the item that are in sight, by those of the line that lie behind.
    fn seen(&self, away: &[[f64; 2]]) -> Vec<[f64; 2]> {
        let last = self.places.len() - 1;
        let at = |t: f64| {
            let i = (t as usize).min(last);
            let next = self.places[(i + 1).min(last)];
            self.places[i] + (next - self.places[i]) * (t - i as f64)
        };
        let mut seen = Vec::new();
        let mut from = 0.0;
        for &[a, b] in away.iter().chain([&[last as f64; 2]]) {
            if a > from {
                seen.push([at(from), at(a)]);
            }
            from = b;
        }
        seen.into_iter().map(|[a, b]: [f64; 2]| [a.min(b), a.max(b)]).collect()
    }
}

/// What is asked about a line of a view.
fn asks(book: &Book, sheet: &Sheet, item: &Item) -> Vec<Ask> {
    let Some(zero) = section::zero(sheet).and_then(|zero| zero.high()) else { return Vec::new() };
    let Some(high) = section::height(sheet, item).map(|high| zero + high) else {
        // It goes away from the eye, and may lie behind itself.
        let runs = across::deep(book, sheet, item).into_iter();
        let ask = |run: across::Deep| {
            let path = path::Path::new(run.ends[0], &[Span::Line { to: run.ends[1] }], TOL).ok()?;
            Some(Ask { laid: Laid { path, high: run.deep.map(|deep| zero + deep) }, places: run.along.to_vec() })
        };
        return runs.filter_map(ask).collect();
    };
    let nodes = |nodes: &[Point2], far: f64| {
        let (path, places) = like(nodes, far)?;
        Some(Ask { laid: Laid { path, high: [high; 2] }, places })
    };
    let at = |p: &Point2| item.place.apply(*p);
    let ask = match &item.body {
        Body::Path(p) => {
            let Place { a, b, t } = item.place;
            let path = Motion::similar(a, b, t).ok().and_then(|motion| motion.path(&p.path, TOL).ok());
            path.map(|path| {
                let places = (0..=path.spans().count()).map(|i| i as f64).collect();
                Ask { laid: Laid { path, high: [high; 2] }, places }
            })
        }
        Body::Line(l) => {
            let close = l.closed.then(|| l.vertices.first()).flatten();
            nodes(&l.vertices.iter().chain(close).map(at).collect::<Vec<_>>(), 0.0)
        }
        Body::Stroke(s) => {
            let far = LIKE * line_radius(item.medium, item.size, s.scale) * item.place.scale();
            let drawn: Vec<Node> = trace(item.medium, item.size, s);
            nodes(&drawn.iter().map(|n| at(&n.at)).collect::<Vec<_>>(), far)
        }
        _ => None,
    };
    ask.into_iter().collect()
}

/// A path through these points that leaves out those which lie no farther than `far` from it, and which of them each of its corners is.
fn like(nodes: &[Point2], far: f64) -> Option<(path::Path, Vec<f64>)> {
    let (start, mut kept) = (*nodes.first()?, vec![0_usize]);
    let near = |from: usize, to: usize| {
        let (a, along) = (nodes[from], nodes[to] - nodes[from]);
        let long = along.length().max(TOL.mm());
        let off = |v: Vec2| (v.cross(along) / long).abs() <= far && (0.0..=long * long).contains(&v.dot(along));
        nodes[from + 1..to].iter().all(|p| off(*p - a))
    };
    for to in 2..nodes.len() {
        let from = *kept.last()?;
        // No longer than this, so a long stroke is not gone through again and again.
        if to - from > 32 || !near(from, to) {
            kept.push(to - 1);
        }
    }
    kept.push(nodes.len() - 1);
    kept.dedup_by(|b, a| nodes[*b].distance(nodes[*a]) <= 2.0 * TOL.mm());
    let spans: Vec<Span> = kept[1..].iter().map(|i| Span::Line { to: nodes[*i] }).collect();
    Some((path::Path::new(start, &spans, TOL).ok()?, kept.into_iter().map(|i| i as f64).collect()))
}

/// Says of lines, each on its view, which stretches of each lie behind; nothing while it cannot.
type Engine<'a> = &'a mut dyn FnMut(&Book, Vec<(SheetId, Laid)>) -> Option<Vec<Vec<[f64; 2]>>>;

/// What is known of a line: for which state of it and which look at the solids, and what lies behind them.
struct Told {
    state: [u32; 3],
    look: u32,
    away: Vec<[f64; 2]>,
}

/// What lies behind the solids in each view, kept so that only what may have changed is asked again.
#[derive(Default)]
pub struct Veils {
    told: Keyed<String, Keyed<String, Told>>,
}

impl Veils {
    /// Tells every line of the views what of it lies behind. `looks` names each view that solids can hide lines on, with a number that is
    /// another once they have changed; `ask` says of lines which stretches of each lie behind, or nothing while it cannot. Whether any
    /// line is drawn otherwise now.
    pub fn tell(&mut self, book: &mut Book, looks: &[(SheetId, u32)], ask: Engine) -> bool {
        let look = |sheet: &Sheet| looks.iter().find(|l| l.0.0 == sheet.head.meta.id).map(|l| l.1);
        self.told.retain(|id, _| looks.iter().any(|l| l.0.0 == *id));
        let (mut lines, mut views) = (Vec::new(), Vec::new());
        for (sheet, look) in book.sheets.iter().filter_map(|s| Some((s, look(s)?))) {
            let id = &sheet.head.meta.id;
            let told = self.told.get_or_insert_with(id.as_str(), || (id.clone(), Keyed::new()));
            // By far the most on a view are the lines that the engine itself drew.
            let line = |i: &&Item| matches!(i.body, Body::Path(_) | Body::Line(_) | Body::Stroke(_));
            let mut new = Vec::new();
            for item in sheet.live().filter(line).filter(|i| !i.stood && !section::is_cut(sheet, i)) {
                let state = state(book, sheet, item);
                if told.get(&item.meta.id).is_none_or(|t| t.state != state || t.look != look) {
                    let asks = asks(book, sheet, item);
                    lines.extend(asks.iter().map(|a| (sheet.id(), a.laid.clone())));
                    new.push((item.meta.id.clone(), Told { state, look, away: Vec::new() }, asks));
                }
            }
            views.push((id.clone(), new));
        }
        if let Some(away) = if lines.is_empty() { Some(Vec::new()) } else { ask(book, lines) } {
            let mut away = away.into_iter();
            for (view, new) in views {
                let told = new.into_iter().map(|(item, mut told, asks)| {
                    let seen = asks.iter().flat_map(|a| a.seen(&away.next().unwrap_or_default())).collect();
                    let end = asks.iter().flat_map(|a| &a.places).fold(0.0, |end: f64, at| end.max(*at));
                    told.away = rest(seen, end);
                    (item, told)
                });
                self.told.get_or_insert_with(view.as_str(), || (view.clone(), Keyed::new())).extend(told);
            }
        }
        self.write(book)
    }

    fn write(&mut self, book: &mut Book) -> bool {
        let mut changed = false;
        for sheet in &mut book.sheets {
            let broken = sheet.head.shows.is_some_and(|shows| shows.hidden);
            let mut told = self.told.get_mut(sheet.head.meta.id.as_str());
            for item in &mut sheet.items {
                let found =
                    told.as_mut().filter(|_| !item.meta.deleted).and_then(|all| all.get_mut(item.meta.id.as_str()));
                let away = found.filter(|t| !t.away.is_empty()).map(|t| &t.away);
                let same = match (&item.veil, away) {
                    (Some(veil), Some(away)) => veil.broken == broken && veil.away == *away,
                    (was, now) => was.is_none() && now.is_none(),
                };
                if !same {
                    changed = true;
                    item.veil = away.map(|away| Box::new(Veil { away: away.clone(), broken }));
                }
            }
        }
        changed
    }
}

/// What of a book the answer for a line hangs on, beside the solids. What stands for a line of another drawing has a nonce that says where.
fn state(book: &Book, sheet: &Sheet, item: &Item) -> [u32; 3] {
    let from = across::line_of(sheet, &item.meta.id).and_then(|(of, _)| book.sheet(&SheetId(of.into())));
    [item.meta.version, item.meta.nonce, from.unwrap_or(sheet).head.meta.version]
}

/// What is left of an item up to `end` beside the stretches that are seen.
fn rest(mut seen: Vec<[f64; 2]>, end: f64) -> Vec<[f64; 2]> {
    sort_by(&mut seen, |a, b| a[0].total_cmp(&b[0]));
    let (mut from, mut away) = (0.0, Vec::new());
    for [a, b] in seen.into_iter().chain([[end; 2]]) {
        // No gap of rounding between two stretches that meet.
        if a - from > 1e-9 {
            away.push([from, a]);
        }
        from = b.max(from);
    }
    away
}
