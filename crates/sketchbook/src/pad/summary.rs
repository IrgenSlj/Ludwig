//! A proposal in one line, for the person who approves it: what it makes, changes and removes, and its checks.

use super::Proposal;
use super::call::length;
use super::checks::failure;
use ludwig_book::card::joined;
use ludwig_book::edit::Edit;
use ludwig_book::inspect::Shape;
use ludwig_book::json;
use ludwig_book::list;
use ludwig_book::loft::Top;
use ludwig_book::model::{Anchor, Body, Definition, How, PartId, Place, SheetId, WHOLE_TURN};
use ludwig_book::placed::holds_outlines;

/// Up to how many lengths the line spells out: more are no reading.
const LENGTHS: usize = 6;

impl Proposal {
    /// How large the closed shapes it makes are together, and where their lower left corner is (S7); none where it makes others too.
    fn size(&self) -> Option<String> {
        let mut all = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for (_, body) in self.made() {
            let Body::Path(p) = body else { return None };
            if !p.path.closed() {
                return None;
            }
            let [left, low, right, high] = Shape { body, place: &Place::IDENTITY }.measure().ok()?.bounds;
            all = [all[0].min(left), all[1].min(low), all[2].max(right), all[3].max(high)];
        }
        let [left, low, right, top] = all;
        let [wide, high, x, y] = [right - left, top - low, left, low].map(short);
        Some(format!("{wide} × {high} mm at {x}, {y}"))
    }

    /// `line on sheet-1: makes 1 item (length 50); 1 check passed.`
    pub fn summary(&self, row: &str, sheet: &str) -> String {
        let made: Vec<_> = self.made().map(|(id, _)| id).collect();
        let changed = self.changed.iter().filter(|c| !made.contains(&&c.id)).count();
        let mut effects: Vec<_> = [("makes", made.len()), ("changes", changed), ("removes", self.removed().count())]
            .into_iter()
            .filter(|&(_, n)| n > 0)
            .map(|(verb, n)| format!("{verb} {}", count(n, "item")))
            .collect();
        let lengths: Vec<_> = self.made().filter_map(|(_, body)| length(body)).collect();
        if let (Some(makes), 1..=LENGTHS) = (effects.first_mut().filter(|_| !made.is_empty()), lengths.len()) {
            let shown: Vec<_> = lengths.iter().map(|&l| short(l)).collect();
            let noun = if lengths.len() == 1 { "length" } else { "lengths" };
            let size = self.size().map(|size| format!("; {size}")).unwrap_or_default();
            makes.push_str(&format!(" ({noun} {}{size})", joined(&shown, ", ")));
        }
        let on = self.layer.as_ref().map(|l| format!(" on the layer {l}")).unwrap_or_default();
        let page = |of: &SheetId| {
            self.edits.iter().any(|e| matches!(e, Edit::AddSheet { id, anchor: Anchor::Page { .. }, .. } if id == of))
        };
        // A sheet that only holds what solids are made from is no drawing, so nothing is said of it.
        let hidden = |of: &SheetId| {
            self.edits
                .iter()
                .any(|e| matches!(e, Edit::AddSheet { id, anchor, .. } if id == of && holds_outlines(anchor)))
        };
        effects.extend(self.figures().filter(|(id, _)| !hidden(id)).map(|(id, name)| {
            let kind = if page(id) { "page" } else { "figure" };
            match self.items_on(id) {
                0 => format!("makes the {kind} {name}"),
                n => format!("makes the {kind} {name} with {}", count(n, "item")),
            }
        }));
        // New marks lie on the sheets there were, or else on a figure made with them.
        if let Some(first) = effects.first_mut() {
            first.push_str(&on);
        }
        let made: Vec<&Definition> = self.parts().map(|(_, part)| part).collect();
        // Many bars of one profile are told in one breath.
        for group in made.chunk_by(|a, b| (&a.of, &a.outline, &a.holes) == (&b.of, &b.outline, &b.holes)) {
            if let [first, _, _, .., last] = group {
                let places = count(group.iter().map(|part| part.places.len()).sum(), "place");
                let called = if first.name == last.name {
                    first.name.clone()
                } else {
                    format!("{} to {}", first.name, last.name)
                };
                effects.push(format!("makes {} solids, {called}, in {places}", group.len()));
                continue;
            }
            for part in group {
                let holes = if part.holes.is_empty() {
                    String::new()
                } else {
                    format!(" with {}", count(part.holes.len(), "hole"))
                };
                let how = match &part.how {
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
                    How::Roof(roof) => match roof.sides.len() {
                        0 => format!("a roof with every side at {} degrees", short(roof.slope)),
                        n => format!("a roof at {} degrees, {} otherwise", short(roof.slope), count(n, "side")),
                    },
                };
                let places = count(part.places.len(), "place");
                effects.push(format!("makes a solid, {}, {how}{holes}, in {places}", part.name));
            }
        }
        if let Some(paper) = &self.paper {
            let size = paper.rect.map_or_else(
                || "endless paper".to_owned(),
                |r| {
                    let size = r.max - r.min;
                    format!("{} × {} mm", short(size.x), short(size.y))
                },
            );
            let scale = paper
                .anchor
                .world_per_unit()
                .map_or_else(|| " without a model scale".into(), |n| format!(" at 1:{}", number(n)));
            effects.push(format!("sets {size}{scale}"));
        }
        let layers: Vec<&str> = self
            .edits
            .iter()
            .filter_map(|e| if let Edit::AddLayer { def, .. } = e { Some(&*def.name) } else { None })
            .collect();
        match &layers[..] {
            [] => {}
            [one] => effects.push(format!("makes the layer {one}")),
            all => effects.push(format!("makes {}: {}", count(all.len(), "layer"), joined(all, ", "))),
        }
        for edit in &self.edits {
            match edit {
                Edit::RenameSheet { name, .. } => effects.push(format!("names the sheet {name}")),
                // The tracing paper over a drawing goes with it.
                Edit::PlaceSheet { .. } => {
                    let said = "puts the drawing on another plane";
                    if !effects.iter().any(|e| e == said) {
                        effects.push(said.into());
                    }
                }
                Edit::SetShows { beyond, hidden, .. } => effects.push(match (beyond, hidden) {
                    (true, true) => "shows what lies beyond the cut, and shows hidden lines".into(),
                    (true, false) => "shows what lies beyond the cut, without hidden lines".into(),
                    (false, _) => "shows the cut alone".into(),
                }),
                Edit::TitleSheet { title: Some(_), .. } => effects.push("sets the title block".into()),
                Edit::TitleSheet { title: None, .. } => effects.push("takes off the title block".into()),
                Edit::SetLayer { def, .. } if !layers.contains(&&*def.name) => {
                    effects.push(format!("changes the layer {}", def.name))
                }
                Edit::DeleteLayer { .. } => effects.push("removes a layer".into()),
                Edit::LeaveOut { .. } => effects.push("changes what a view leaves out".into()),
                Edit::AddPrint { def, .. } => effects.push(format!("makes the print look {}", def.name)),
                Edit::SetPrint { def, .. } => effects.push(format!("changes the print look {}", def.name)),
                Edit::DeletePrint { .. } => effects.push("removes a print look".into()),
                Edit::AddEye { def, .. } => {
                    let kind = if def.walk.is_some() { "walk" } else { "view" };
                    effects.push(format!("keeps the {kind} {}", def.name));
                }
                Edit::SetEye { def, .. } => effects.push(format!("changes the kept view {}", def.name)),
                Edit::DeleteEye { .. } => effects.push("removes a kept view".into()),
                Edit::MoveEye { .. } => effects.push("sorts the kept views".into()),
                Edit::AddType { def, .. } => effects.push(format!("keeps the part type {}", def.name)),
                Edit::SetType { def, .. } => effects.push(format!("changes {} for the next part", def.name)),
                Edit::AddMaterial { def, .. } => effects.push(format!("makes the material {}", def.name)),
                Edit::SetMaterial { def, .. } => {
                    effects.push(format!("changes the material {} and all that is of it", def.name));
                }
                Edit::DeleteMaterial { .. } => effects.push("removes a material".into()),
                Edit::AddLevel { def, .. } => effects.push(format!("names the level {}", def.name)),
                Edit::SetLevel { def, .. } => effects.push(format!("changes the level {}", def.name)),
                Edit::DeleteLevel { .. } => effects.push("removes a level".into()),
                Edit::AddGrid { def, .. } | Edit::SetGrid { def, .. } => {
                    effects.push(format!("the grid has {} lines across and {} up", def.across.len(), def.up.len()));
                }
                Edit::DeleteGrid { .. } => effects.push("removes the grid".into()),
                Edit::PrintIn { print: Some(_), .. } => effects.push("prints the page in that look".into()),
                Edit::PrintIn { print: None, .. } => effects.push("prints the page as drawn".into()),
                Edit::LegendSheet { legend: true, .. } => effects.push("stands a legend on the page".into()),
                Edit::LegendSheet { legend: false, .. } => effects.push("takes off the legend".into()),
                Edit::ListParts { of, at, .. } => {
                    let what = list::kind(of).to_ascii_lowercase();
                    effects.push(match at {
                        Some(_) => format!("lists the {what} on the page"),
                        None => format!("takes the list of {what} off the page"),
                    });
                }
                Edit::SetFamily { .. } => effects.push("changes the named values or types of the block".into()),
                Edit::FitView { .. } => effects.push("gives a copy another type or other values".into()),
                Edit::Resize { .. } => effects.push("shows a figure at another size or mirrored".into()),
                Edit::ShowWithin { .. } => effects.push("changes which part of its figure a view shows".into()),
                Edit::TitleView { titled: true, .. } => effects.push("writes a view's name and scale under it".into()),
                Edit::TitleView { titled: false, .. } => effects.push("takes the title off a view".into()),
                _ => {}
            }
        }
        let of = |is: fn(&Edit) -> bool| self.edits.iter().filter(|e| is(e)).count();
        match of(|e| matches!(e, Edit::DeletePart { .. })) {
            0 => {}
            1 => effects.push("removes a solid".into()),
            n => effects.push(format!("removes {n} solids")),
        }
        for (n, does, how) in [
            (of(|e| matches!(e, Edit::Lay { .. })), "puts", "on another layer"),
            (of(|e| matches!(e, Edit::Restyle { .. })), "gives", "another look"),
            (of(|e| matches!(e, Edit::Refill { .. })), "gives", "another hatch"),
            (of(|e| matches!(e, Edit::Raise { .. })), "lays", "on top"),
            (of(|e| matches!(e, Edit::Lower { .. })), "lays", "at the bottom"),
        ] {
            if n > 0 {
                effects.push(format!("{does} {} {how}", count(n, "item")));
            }
        }
        // What a cut or a copy leaves in a group is no news.
        let tied: Vec<bool> = (self.edits.iter())
            .filter_map(|e| if let Edit::Tie { group, .. } = e { Some(group.is_some()) } else { None })
            .collect();
        if let Some(&on) = tied.first().filter(|_| tied.len() == self.edits.len()) {
            let items = count(tied.len(), "item");
            effects.push(if on { format!("ties {items} in a group") } else { format!("takes {items} out of a group") });
        }
        let reach = &self.reach;
        if !reach.edges.is_empty() {
            effects.push(format!("moves {}", count(reach.edges.len(), "edge")));
        }
        // One that goes is told as removed, not as changed.
        let goes = |id: &PartId| self.edits.iter().any(|e| matches!(e, Edit::DeletePart { id: gone } if gone == id));
        let changed: Vec<_> = reach.parts.iter().filter(|p| !goes(&p.id)).collect();
        if let [_, _, _, ..] = changed[..] {
            effects.push(format!("changes {} solids", changed.len()));
        } else {
            for part in changed {
                effects.push(format!("changes the solid {} in {}", part.name, count(part.places, "place")));
            }
        }
        if !reach.sheets.is_empty() {
            effects.push(format!("shows on {}", count(reach.sheets.len(), "other sheet")));
        }
        if self.back {
            effects.insert(0, "takes back the last change".into());
        }
        if effects.is_empty() {
            effects.push("changes nothing".into());
        }
        let unresolved = |body: &Body| matches!(body, Body::Dimension(d) if d.unresolved);
        let unresolved = self.changed.iter().filter(|c| unresolved(&c.body)).count();
        if unresolved > 0 {
            effects.push(format!("leaves {} unresolved", count(unresolved, "dimension")));
        }
        let failed: Vec<_> = self.verdicts.iter().filter(|v| !v.ok()).map(failure).collect();
        let checks = match (self.verdicts.len(), failed.len()) {
            (0, _) => "no checks".to_owned(),
            (n, 0) => format!("{} passed", count(n, "check")),
            (n, f) => format!("{f} of {} failed: {}", count(n, "check"), joined(&failed, "; ")),
        };
        let notes: String = self.notes.iter().map(|note| format!("{note}; ")).collect();
        format!("{row} on {sheet}: {}; {notes}{checks}.", joined(&effects, ", "))
    }
}

/// To a thousandth of a sheet unit, the way a person reads a length.
fn short(length: f64) -> String {
    number((length * 1000.0).round() / 1000.0)
}

/// As the book writes it, without a trailing `.0`: the standard printer would add 9 KB to the page's module.
pub(super) fn number(x: f64) -> String {
    let text = json::to_string(&x);
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

pub(super) fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}
