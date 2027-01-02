//! A proposal in one line, for the person who approves it: what it makes, changes and removes, and its checks.

mod edits;
mod solids;

use super::Proposal;
use super::call::length;
use super::checks::failure;
use ludwig_book::card::joined;
use ludwig_book::edit::Edit;
use ludwig_book::inspect::Shape;
use ludwig_book::json;
use ludwig_book::model::{Body, Definition, PartId, Place, SheetId};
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
        let mut effects = self.items();
        effects.extend(self.drawings());
        // New marks lie on the sheets there were, or else on a figure made with them.
        if let (Some(first), Some(layer)) = (effects.first_mut(), &self.layer) {
            first.push_str(&format!(" on the layer {layer}"));
        }
        effects.extend(solids::made(&self.parts().map(|(_, part)| part).collect::<Vec<&Definition>>()));
        effects.extend(self.page());
        effects.extend(self.told());
        effects.extend(self.counted());
        effects.extend(self.reached());
        if self.back {
            effects.insert(0, "takes back the last change".into());
        }
        let nothing = effects.is_empty() && self.notes.is_empty();
        debug_assert!(!nothing || self.edits.is_empty(), "nobody is told of {:?}", self.edits);
        if nothing {
            effects.push("changes nothing".into());
        }
        let unresolved = |body: &Body| matches!(body, Body::Dimension(d) if d.unresolved);
        let unresolved = self.changed.iter().filter(|c| unresolved(&c.body)).count();
        if unresolved > 0 {
            effects.push(format!("leaves {} unresolved", count(unresolved, "dimension")));
        }
        let effects = Some(joined(&effects, ", ")).filter(|all| !all.is_empty());
        let all: Vec<String> = effects.into_iter().chain(self.notes.iter().cloned()).chain([self.checked()]).collect();
        format!("{row} on {sheet}: {}.", joined(&all, "; "))
    }

    /// The items on the sheets there are: how many it makes, changes and removes, and the lengths of a few new ones.
    fn items(&self) -> Vec<String> {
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
        effects
    }

    /// The drawings it makes, by name. A sheet that only holds what solids are made from is none, so nothing is said of it.
    fn drawings(&self) -> impl Iterator<Item = String> {
        let hidden = |of: &SheetId| {
            self.edits.iter().any(|e| match e {
                Edit::AddSheet { id, anchor, .. } => id == of && holds_outlines(anchor),
                Edit::KeepOutlines { sheet } => sheet == of,
                _ => false,
            })
        };
        self.figures().filter(move |(id, _)| !hidden(id)).map(|(id, name)| match self.items_on(id) {
            0 => format!("makes the drawing {name}"),
            n => format!("makes the drawing {name} with {}", count(n, "item")),
        })
    }

    /// The paper and the scale it sets.
    fn page(&self) -> Option<String> {
        let paper = self.paper.as_ref()?;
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
        Some(format!("sets {size}{scale}"))
    }

    /// The layers it makes, then what else each edit does, in order; the same words are said once, as of a drawing and the
    /// tracing paper over it.
    fn told(&self) -> Vec<String> {
        let layers: Vec<&str> = (self.edits.iter())
            .filter_map(|e| if let Edit::AddLayer { def, .. } = e { Some(&*def.name) } else { None })
            .collect();
        let mut out = match &layers[..] {
            [] => Vec::new(),
            [one] => vec![format!("makes the layer {one}")],
            all => vec![format!("makes {}: {}", count(all.len(), "layer"), joined(all, ", "))],
        };
        for said in self.edits.iter().filter_map(|e| edits::said(e, &layers)) {
            if !out.contains(&said) {
                out.push(said);
            }
        }
        out
    }

    /// What is told by its number: solids that go, and items that lie or look otherwise.
    fn counted(&self) -> Vec<String> {
        let of = |is: fn(&Edit) -> bool| self.edits.iter().filter(|e| is(e)).count();
        let mut out = Vec::new();
        match of(|e| matches!(e, Edit::DeletePart { .. })) {
            0 => {}
            1 => out.push("removes a solid".into()),
            n => out.push(format!("removes {n} solids")),
        }
        for (n, does, how) in [
            (of(|e| matches!(e, Edit::Lay { .. })), "puts", "on another layer"),
            (of(|e| matches!(e, Edit::Restyle { .. })), "gives", "another look"),
            (of(|e| matches!(e, Edit::Refill { .. })), "gives", "another hatch"),
            (of(|e| matches!(e, Edit::Retext { .. })), "gives", "another text"),
            (of(|e| matches!(e, Edit::Raise { .. })), "lays", "on top"),
            (of(|e| matches!(e, Edit::Lower { .. })), "lays", "at the bottom"),
        ] {
            if n > 0 {
                out.push(format!("{does} {} {how}", count(n, "item")));
            }
        }
        match of(|e| matches!(e, Edit::MarkPart { .. } | Edit::MarkItem { .. })) {
            0 => {}
            n => out.push(format!("changes what is hidden or locked of {}", count(n, "thing"))),
        }
        // What a cut or a copy leaves in a group is no news.
        let tied: Vec<bool> = (self.edits.iter())
            .filter_map(|e| if let Edit::Tie { group, .. } = e { Some(group.is_some()) } else { None })
            .collect();
        if let Some(&on) = tied.first().filter(|_| tied.len() == self.edits.len()) {
            let items = count(tied.len(), "item");
            out.push(if on { format!("ties {items} in a group") } else { format!("takes {items} out of a group") });
        }
        out
    }

    /// The edges it moves, and the solids and the other sheets that follow.
    fn reached(&self) -> Vec<String> {
        let (reach, mut out) = (&self.reach, Vec::new());
        if !reach.edges.is_empty() {
            out.push(format!("moves {}", count(reach.edges.len(), "edge")));
        }
        // One that goes is told as removed, not as changed.
        let goes = |id: &PartId| self.edits.iter().any(|e| matches!(e, Edit::DeletePart { id: gone } if gone == id));
        let changed: Vec<_> = reach.parts.iter().filter(|p| !goes(&p.id)).collect();
        match changed[..] {
            [_, _, _, ..] => out.push(format!("changes {} solids", changed.len())),
            _ => out.extend(
                changed.iter().map(|p| format!("changes the solid {} in {}", p.name, count(p.places, "place"))),
            ),
        }
        if !reach.sheets.is_empty() {
            out.push(format!("shows on {}", count(reach.sheets.len(), "other sheet")));
        }
        out
    }

    fn checked(&self) -> String {
        let failed: Vec<_> = self.verdicts.iter().filter(|v| !v.ok()).map(failure).collect();
        match (self.verdicts.len(), failed.len()) {
            (0, _) => "no checks".to_owned(),
            (n, 0) => format!("{} passed", count(n, "check")),
            (n, f) => format!("{f} of {} failed: {}", count(n, "check"), joined(&failed, "; ")),
        }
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
