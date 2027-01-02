//! Site by hand and by call (4.16): ground over a closed outline, as high as one says at some places and even between them; or water in it, up to
//! one level. The drawing shows the faces of the ground before it is made.

use crate::Command;
use crate::extrude::{self, NO_FIGURE, NONE_CLOSED, changed_by, closed, figure, first_outline, on_figure, stood};
use crate::fields;
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown, unused};
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::Value;
use ludwig_book::model::{Definition, How, ItemId, Sheet};
use ludwig_book::paint::{Geom, Part as Drawn};
use ludwig_book::terrain::Terrain;
use ludwig_math::vec::Point2;
use ludwig_ops::table::ludwig;
use ludwig_plane::terrain::NEAR;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, GUIDE, InSpace, Outcome, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Ground between heights, or water, over an outline.",
    Entry::tool(
        &ludwig::SITE,
        tool,
        Call::new(
            call,
            r#"{"outline":"room","heights":[[0,0,0],[5000,0,0],[5000,4000,600],[0,4000,600]],"depth":1000}"#,
        ),
    ),
    &[
        fields::OUTLINE,
        (
            "heights",
            r#"{"type":"array","items":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3},"minItems":1,"maxItems":500,"description":"Places on the drawing and how high the ground lies over its plane there, [x,y,z] in mm, all of them; it is even between them."}"#,
        ),
        fields::LEVEL,
        extrude::DEPTH,
        fields::NAME,
        fields::PART,
        fields::LAYER,
    ],
);

/// How far new ground goes down under its lowest place, and new water under its level, mm.
const DEPTHS: [f64; 2] = [1000.0, 500.0];
const NO_HEIGHT: &str = "click a place first, and type how high the ground lies there";

/// `{"outline": item id, "heights": [[x, y, z], ...], "depth": mm}` on a figure: ground over that path. `{"outline": item id, "level": mm,
/// "depth": mm}`: water in it. With `"part"` that ground is changed: what is named is new, all else of it stays.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let mut level = None;
    let mut edits = extrude::called(args, cx, |fields, _, around, was| {
        let read = |e: ludwig_book::json::Error| e.to_string();
        let depth = fields.opt::<f64>("depth").map_err(read)?;
        level = fields.opt::<f64>("level").map_err(read)?;
        let heights = fields.opt::<Vec<[f64; 3]>>("heights").map_err(read)?;
        let was = match was {
            Some(How::Ground(ground)) => Some(ground),
            Some(How::Depth(_)) => {
                return Err("water is a solid by its depth: `extrude` changes that, and `move` its level".into());
            }
            Some(how) => return Err(changed_by(how).into()),
            None => None,
        };
        match (level, &heights, was) {
            (Some(_), None, None) => return Ok(How::Depth(depth.unwrap_or(DEPTHS[1]))),
            (Some(_), ..) => {
                return Err("`level` is how high water stands, and `heights` how ground lies: give one of them".into());
            }
            _ => {}
        }
        let heights = heights.map(|all| all.into_iter().map(|[x, y, z]| (Point2::new(x, y), z)).collect());
        let ground = Terrain {
            heights: heights
                .or(was.map(|g| g.heights.clone()))
                .ok_or("say how high the ground lies: `heights`, or `level` for water")?,
            depth: depth.or(was.map(|g| g.depth)).unwrap_or(DEPTHS[0]),
        };
        if let Some(why) = ground.fault() {
            return Err(why.into());
        }
        ground.over(around).map_err(|e| e.to_string())?;
        Ok(How::Ground(ground))
    })?;
    if let Some(level) = level {
        let (_, frame) = figure(cx)?;
        for edit in &mut edits {
            if let Edit::AddPart { def, .. } = edit {
                fill(def, frame, level);
            }
        }
    }
    Ok(edits)
}

/// Makes this solid water that stands up to `level` over the plane of the figure.
fn fill(def: &mut Definition, figure: Frame, level: f64) {
    let (How::Depth(depth), Frame::Plane { u, v, .. }) = (&def.how, figure) else { return };
    def.places = vec![Frame::Plane { origin: stood(figure, Point2::ORIGIN, level - depth), u, v }].into();
    def.about = About { role: Some(Role::Water), ..std::mem::take(&mut def.about) };
}

fn tool() -> Box<dyn Tool> {
    let ground = Terrain { heights: Vec::new(), depth: DEPTHS[0] };
    hand(Siting { ground, high: 0.0, water: None, of: None })
}

/// The outline is picked, then places, each with the height typed after it; Enter makes the ground. Water needs no place.
struct Siting {
    ground: Terrain,
    /// How high the ground lies at the last place and the next, or the water stands.
    high: f64,
    /// How deep the water is, where it is water.
    water: Option<f64>,
    of: Option<ItemId>,
}

impl Siting {
    /// Takes this outline; where it has ground already, that is changed.
    fn took(&mut self, outline: ItemId, cx: &Cx) {
        self.ground.heights.clear();
        if self.water.is_none()
            && let Some(How::Ground(ground)) = extrude::made_so(cx, &outline, &How::Ground(self.ground.clone()))
        {
            self.ground = ground.clone();
        }
        self.again();
        self.of = Some(outline);
    }

    /// Goes on from the height of the last place.
    fn again(&mut self) {
        self.high = self.ground.heights.last().map_or(self.high, |(_, high)| *high);
    }

    /// Takes this place, as high as the last one: one that has a height already is the last now, so what is typed next is its.
    fn rise(&mut self, at: Point2) {
        self.ground.heights.retain(|(p, _)| p.distance(at) >= NEAR);
        self.ground.heights.push((at, self.high));
    }

    fn make(&mut self, cx: &mut Cx) -> Outcome {
        let Some(of) = self.of.clone() else { return Outcome::refusal(NONE_CLOSED) };
        let made = if let Some(depth) = self.water {
            self.flooded(cx, of, depth)
        } else if self.ground.heights.is_empty() {
            return Outcome::refusal(NO_HEIGHT);
        } else {
            let (ground, mut why) = (&self.ground, None);
            let sheet = cx.active().and_then(|s| closed(s.item(&of)?));
            if let Some(Err(e)) = sheet.map(|path| ground.over(&path)) {
                why = Some(e.to_string());
            }
            match why {
                Some(why) => Err(why),
                None => extrude::made_of(cx, &[of], |_| Ok(How::Ground(ground.clone())))
                    .map_err(std::borrow::Cow::into_owned),
            }
        };
        match made {
            Ok(made) => {
                self.forget();
                made
            }
            Err(why) => Outcome::refusal(why),
        }
    }

    fn flooded(&self, cx: &mut Cx, of: ItemId, depth: f64) -> Result<Outcome, String> {
        let (sheet, frame) = figure(cx)?;
        let mut def = extrude::part(cx, (sheet, frame), of, Vec::new(), How::Depth(depth));
        fill(&mut def, frame, self.high);
        Ok(extrude::made(cx, def))
    }

    /// The outline, and the edges of the ground's faces, or of the water's surface, in the plan and in the model.
    fn show(&self, cx: &Cx, next: Option<Point2>) -> Outcome {
        let Ok((sheet, frame)) = figure(cx) else { return Outcome::clear() };
        let Some(path) = self.path(sheet) else { return Outcome::clear() };
        let (mut pairs, mut edges, mut why) = (Vec::new(), Vec::new(), None);
        let mut edge = |a: (Point2, f64), b: (Point2, f64)| edges.push([a, b].map(|(p, high)| stood(frame, p, high)));
        if self.water.is_some() {
            let round = ludwig_book::loft::corners(&path).unwrap_or_default();
            for (a, b) in round.iter().zip(round.iter().cycle().skip(1)) {
                edge((*a, self.high), (*b, self.high));
            }
        } else {
            let mut ground = self.ground.clone();
            let new = next.filter(|at| ground.heights.iter().all(|(p, _)| p.distance(*at) >= NEAR));
            ground.heights.extend(new.map(|at| (at, self.high)));
            match ground.over(&path) {
                Ok(laid) => {
                    for ring in &laid.top.faces {
                        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                            let [a, b] = [a, b].map(|k| laid.top.corners[*k]);
                            edge(a, b);
                            pairs.push([a.0, b.0]);
                        }
                    }
                }
                Err(e) if !ground.heights.is_empty() => why = Some(e.to_string()),
                Err(_) => {}
            }
        }
        let lines = Geom::Lines { segs: pairs, width: 1.5 * cx.units_per_px };
        let shown = shown(Some(Drawn { geom: lines, colour: GUIDE }), vec![drawn(cx, path)]);
        Outcome { said: why, ..shown.in_space(InSpace { edges, ..InSpace::default() }) }
    }

    fn path(&self, sheet: &Sheet) -> Option<ludwig_plane::path::Path> {
        closed(sheet.item(self.of.as_ref()?)?)
    }
}

impl Steps for Siting {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if self.of.is_none() { Takes::Outline } else { Takes::Place(None) }
    }

    fn step(&mut self, Found { at, curve, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if self.of.is_none() {
            return first_outline(cx, (curve, at), take, |outline, cx| {
                self.took(outline, cx);
                Some(self.show(cx, None))
            });
        }
        if self.water.is_some() {
            return if take { self.make(cx) } else { self.show(cx, None) };
        }
        if take {
            self.rise(at);
        }
        self.show(cx, Some(at))
    }

    fn given(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let of = if figure(cx).is_ok() { extrude::outlines(cx, &items) } else { Vec::new() };
        match <[ItemId; 1]>::try_from(of) {
            Ok([one]) => {
                self.took(one, cx);
                self.show(cx, None)
            }
            Err(_) => unused(&items, NONE_CLOSED),
        }
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        let level = |this: &mut Self, high: f64| {
            this.high = high;
            if let (None, Some(last)) = (this.water, this.ground.heights.last_mut()) {
                last.1 = high;
            }
        };
        match act {
            Act::Cycle => self.water = if self.water.is_some() { None } else { Some(DEPTHS[1]) },
            Act::Measure(high) => level(self, *high),
            Act::Text { text, .. } => {
                let typed = numbers(text);
                let [high, deep] = [0, 1].map(|k| typed.get(k).copied().flatten());
                if let Some(high) = high {
                    level(self, high);
                }
                if let Some(deep) = deep.filter(|deep| *deep > 0.0) {
                    *self.water.as_mut().unwrap_or(&mut self.ground.depth) = deep;
                }
            }
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        self.of.is_some().then(|| self.make(cx))
    }

    fn back(&mut self) {
        if self.ground.heights.pop().is_none() {
            self.of = None;
        }
        self.again();
    }

    fn forget(&mut self) {
        self.of = None;
        self.ground.heights.clear();
    }

    fn begun(&self) -> bool {
        self.of.is_some()
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match (&self.of, self.water) {
            _ if !on_figure(at) => NO_FIGURE,
            (None, None) => "Pick the outline of the ground · Tab for water",
            (None, Some(_)) => "Pick the outline of the water · Tab for ground",
            (Some(_), None) => "Click a place, then type how high the ground lies there · Enter makes it · Esc cancels",
            (Some(_), Some(_)) => "Type how high the water stands · Enter makes it · Esc cancels",
        };
        // A number is kept by its name for the next time, so the two depths have one each.
        let (of, high, depth, deep): (&[&str], _, _, _) = match self.water {
            Some(deep) => (&["level"], "Level", "How deep", deep),
            None => (&["heights"], "Height there", "Depth", self.ground.depth),
        };
        let step = if self.of.is_some() { Step::Own(high) } else { Step::default() };
        Talk::new(wants)
            .step(step)
            .number(of, high, Number::offset(Some(self.high)).once())
            .number(&["depth"], depth, Number::size(Some(deep)))
            .is(&["level"], "Water", self.water.is_some())
    }
}
