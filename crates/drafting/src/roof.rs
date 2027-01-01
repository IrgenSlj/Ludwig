//! Roof by a pick and by call (6.2): every side of a closed outline leans in by one slope until they meet, and a side that is picked stands as a
//! gable, or takes a slope of its own. The drawing shows its hips, valleys and ridges before it is made.

use crate::Command;
use crate::extrude::{self, NO_FIGURE, NONE_CLOSED, changed_by, closed, figure, first_outline, on_figure};
use crate::fields;
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown, unused};
use ludwig_book::edit::Edit;
use ludwig_book::json::Value;
use ludwig_book::model::{Body, Book, How, ItemId, Sheet};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_book::refs::CurveRef;
use ludwig_book::roof::{GABLE, Raised, Roof, Side};
use ludwig_ops::table::ludwig;
use ludwig_plane::path::Path as Laid;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, InSpace, Outcome, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "A roof over an outline, hipped or with gables.",
    Entry::tool(
        &ludwig::ROOF,
        tool,
        Call::new(call, r#"{"outline":"room","slope":35,"slopes":[{"item":"room","span":1,"slope":90}]}"#),
    ),
    &[
        fields::OUTLINE,
        (
            "slope",
            r#"{"type":"number","exclusiveMinimum":0,"maximum":90,"description":"How steep every side is, in degrees; its height follows. The outline is the edge of the roof."}"#,
        ),
        (
            "slopes",
            r#"{"type":"array","items":{"type":"object","properties":{"item":{"type":"string","minLength":1},"span":{"type":"integer","minimum":0},"slope":{"type":"number","exclusiveMinimum":0,"maximum":90}},"required":["item","slope"],"additionalProperties":false},"description":"The sides with a slope of their own, all of them; 90 is a gable, [] for none."}"#,
        ),
        fields::HOLES,
        fields::NAME,
        fields::ORIGINS,
        fields::SHIFTS,
        fields::PART,
        fields::LAYER,
    ],
);

/// As steep as a new roof is.
const USUAL: f64 = 35.0;
pub(crate) const GONE: &str = "a slope is of a side of the outline or of a hole in it";

/// The roof over these paths of the figure, its outline first.
fn over(sheet: &Sheet, roof: &Roof, paths: &[ItemId]) -> Result<(Vec<Laid>, Raised), String> {
    let mut all = Vec::with_capacity(paths.len());
    for id in paths {
        let item = sheet.item(id).ok_or(NONE_CLOSED)?;
        let Body::Path(path) = &item.body else { return Err(NONE_CLOSED.into()) };
        all.push((id, &path.names, closed(item).ok_or(NONE_CLOSED)?));
    }
    let rings: Vec<_> = all.iter().map(|(id, names, path)| (*id, *names, path)).collect();
    let up = roof.over(&rings).map_err(|e| e.to_string())?;
    Ok((all.into_iter().map(|(.., path)| path).collect(), up))
}

/// Why a roof can't stand over this outline with these holes. A slope of a side that it has not is let go,
/// and whether there was one is the answer.
pub(crate) fn fits(sheet: &Sheet, outline: &ItemId, holes: &[ItemId], how: &mut How) -> Result<bool, String> {
    let How::Roof(roof) = how else { return Ok(false) };
    let had = roof.sides.len();
    let paths: Vec<ItemId> = std::iter::once(outline).chain(holes).cloned().collect();
    roof.sides.retain(|s| paths.contains(&s.of.item));
    over(sheet, roof, &paths).map(|_| roof.sides.len() < had)
}

/// `{"outline": item id, "slope": degrees, "slopes": [{"item": id, "span": n, "slope": degrees}, ...]}` on a figure: the roof over that path,
/// round the closed paths in it. The rest is as for Extrude.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    extrude::called(args, cx, |fields, sheet, _, was| {
        let was = match was {
            Some(How::Roof(roof)) => Some(roof),
            Some(how) => return Err(changed_by(how).into()),
            None => None,
        };
        let read = |e: ludwig_book::json::Error| e.to_string();
        let slope = fields.opt::<f64>("slope").map_err(read)?.or(was.map(|r| r.slope));
        let sides = fields.opt::<Vec<Side>>("slopes").map_err(read)?;
        if let Some(sides) = &sides {
            let there = |s: &Side| match sheet.item(&s.of.item).map(|i| &i.body) {
                Some(Body::Path(p)) => p.names.index(s.of.span, p.path.curves().len()).is_some(),
                _ => false,
            };
            if !sides.iter().all(there) {
                return Err(GONE.into());
            }
        }
        let sides = sides.or(was.map(|r| r.sides.clone())).unwrap_or_default();
        let roof = Roof { slope: slope.ok_or("say how steep it is: `slope`")?, sides };
        roof.fault().map_or(Ok(How::Roof(roof)), |why| Err(why.into()))
    })
}

fn tool() -> Box<dyn Tool> {
    hand(Roofing { roof: Roof { slope: USUAL, sides: Vec::new() }, side: GABLE, of: Vec::new() })
}

/// The outline is picked, then the sides that are otherwise, as often as one likes; a click beside them, or Enter, makes it.
struct Roofing {
    /// Its slope stays for the next one, the sides go.
    roof: Roof,
    /// What a picked side gets.
    side: f64,
    of: Vec<ItemId>,
}

impl Roofing {
    /// Takes these outlines; one that has a roof already is changed from what that is.
    fn took(&mut self, of: Vec<ItemId>, cx: &Cx) {
        self.roof.sides.clear();
        if let [one] = &of[..]
            && let Some(How::Roof(roof)) = extrude::made_so(cx, one, &How::Roof(self.roof.clone()))
        {
            self.roof = roof.clone();
        }
        self.of = of;
    }

    /// The paths each outline's roof stands over: it and its holes.
    fn paths(&self, book: &Book, sheet: &Sheet) -> Vec<Vec<ItemId>> {
        let of = |id: &ItemId| Some([vec![id.clone()], extrude::holes_in(book, sheet, id)?].concat());
        self.of.iter().filter_map(of).collect()
    }

    fn make(&mut self, cx: &mut Cx) -> Outcome {
        let how = How::Roof(self.roof.clone());
        match extrude::made_of(cx, &self.of, |_| Ok(how.clone())) {
            Ok(made) => {
                self.forget();
                made
            }
            Err(why) => Outcome::refusal(why),
        }
    }

    /// The outlines, and the hips, valleys and ridges over them, in the plan and in the model.
    fn show(&self, cx: &Cx) -> Outcome {
        let Ok((sheet, frame)) = figure(cx) else { return Outcome::clear() };
        let (mut paths, mut pairs, mut edges) = (Vec::new(), Vec::new(), Vec::new());
        let mut why = None;
        for of in self.paths(cx.book, sheet) {
            let (rings, up) = match over(sheet, &self.roof, &of) {
                Ok(all) => all,
                Err(e) => {
                    why = Some(e);
                    paths.extend(extrude::rings(&of[0], cx).into_iter().flatten());
                    continue;
                }
            };
            paths.extend(rings.into_iter().map(|path| drawn(cx, path)));
            for ring in up.roof.faces.iter().flat_map(|f| &f.loops) {
                for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    let [a, b] = [a, b].map(|k| up.roof.corners[*k]);
                    edges.push([a, b].map(|(p, high)| extrude::stood(frame, p, high)));
                    if a.1 + b.1 > 0.0 {
                        pairs.push([a.0, b.0]);
                    }
                }
            }
        }
        let lines = Geom::Lines { segs: pairs, width: 1.5 * cx.units_per_px };
        let shown = shown(Some(Drawn { geom: lines, colour: GUIDE }), paths);
        Outcome { said: why, ..shown.in_space(InSpace { edges, ..InSpace::default() }) }
    }

    fn turn(&mut self, side: CurveRef) {
        let now = self.roof.at(&side);
        self.roof.set(side, if now == self.side { self.roof.slope } else { self.side });
    }
}

impl Steps for Roofing {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.of.is_empty() { Takes::Outline } else { Takes::Curve }
    }

    fn step(&mut self, Found { at, curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.of.is_empty() {
            return first_outline(cx, (curve, at), take, |outline, cx| {
                self.took(vec![outline], cx);
                Some(self.show(cx))
            });
        }
        let Ok((sheet, _)) = figure(cx) else { return Outcome::refusal(NO_FIGURE) };
        let side = curve.ok().filter(|key| self.paths(cx.book, sheet).iter().flatten().any(|id| *id == key.item));
        match side {
            Some(side) if take => self.turn(side),
            None if take => return self.make(cx),
            _ => {}
        }
        self.show(cx)
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let of = if figure(cx).is_ok() { extrude::outlines(cx, &items) } else { Vec::new() };
        self.took(of, cx);
        if self.of.is_empty() { unused(&items, NONE_CLOSED) } else { self.show(cx) }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let slope = |n: Option<f64>| n.filter(|n| *n > 0.0 && *n <= GABLE);
        match act {
            Act::Text { text, .. } => {
                let typed = numbers(text);
                let [all, side] = [0, 1].map(|k| slope(typed.get(k).copied().flatten()));
                self.roof.slope = all.unwrap_or(self.roof.slope);
                self.side = side.unwrap_or(self.side);
            }
            Act::Measure(n) => match slope(Some(*n)) {
                Some(n) => self.roof.slope = n,
                None => return Heard::Done(Outcome::refusal("a slope is more than 0 degrees and at most 90, a gable")),
            },
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        (!self.of.is_empty()).then(|| self.make(cx))
    }

    fn back(&mut self) {
        if self.roof.sides.pop().is_none() {
            self.of.clear();
        }
    }

    fn forget(&mut self) {
        self.of.clear();
        self.roof.sides.clear();
    }

    fn begun(&self) -> bool {
        !self.of.is_empty()
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.of.is_empty() {
            _ if !on_figure(at) => NO_FIGURE,
            true => "Pick the outline: the edge of the roof",
            false => "Click a side to make it a gable, and again to slope it · Enter makes it · Esc cancels",
        };
        Talk::new(wants).number(&["slope"], "Slope", Number::angle(Some(self.roof.slope))).number(
            &["slopes"],
            "A picked side",
            Number::angle(Some(self.side)),
        )
    }
}
