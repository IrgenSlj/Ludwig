//! What one edit does, in the words of the line that a person says yes to.

use ludwig_book::edit::Edit;
use ludwig_book::list;

/// The words for `edit`, given the names of the layers made with it; `None` where the line tells it another way. Every edit is
/// named, so the compiler asks about a new one: a kind left out here would go by unseen.
pub(super) fn said(edit: &Edit, made: &[&str]) -> Option<String> {
    Some(match edit {
        // Items and solids are counted, a new drawing and a new layer are named, and a page's paper has its size.
        Edit::Add { .. }
        | Edit::Delete { .. }
        | Edit::Place { .. }
        | Edit::TurnOver { .. }
        | Edit::Reshape { .. }
        | Edit::RebuildPath { .. }
        | Edit::Recut { .. }
        | Edit::Retext { .. }
        | Edit::Restyle { .. }
        | Edit::Refill { .. }
        | Edit::Raise { .. }
        | Edit::Lower { .. }
        | Edit::Lay { .. }
        | Edit::Tie { .. }
        | Edit::MarkItem { .. }
        | Edit::MarkPart { .. }
        | Edit::Lift { .. }
        | Edit::AddPart { .. }
        | Edit::SetPart { .. }
        | Edit::DeletePart { .. }
        | Edit::AddSheet { .. }
        | Edit::AddView { .. }
        | Edit::AddLayer { .. }
        | Edit::StyleSheet { .. }
        | Edit::ScaleSheet { .. } => return None,
        // What a run of a recipe made is told itself, and the row says what it lets go of.
        Edit::AddUse { .. } | Edit::SetUse { .. } | Edit::DeleteUse { .. } => return None,
        // The pieces of a hatch that was cut lie where it lay, and a new view stands on the side it is named for.
        Edit::Above { .. } | Edit::StandView { .. } => return None,
        // The row tells these with the sheet's name, in its notes.
        Edit::SheetState { .. } | Edit::MoveSheet { .. } | Edit::DeleteSheet { .. } | Edit::KeepOutlines { .. } => {
            return None;
        }
        Edit::SetHome { .. } => "changes how the sheet opens".into(),
        Edit::Below { .. } => "changes how strong shows what lies below the sketch".into(),
        Edit::Sun { .. } => "changes where the light on the sketch comes from".into(),
        Edit::Hang { .. } => "changes the files and links of the sketch".into(),
        Edit::TurnSheet { .. } => "makes the sheet another kind of paper".into(),
        Edit::FileSheet { folder, .. } => filed(folder.as_deref()),
        Edit::RenameSheet { name, .. } => format!("names the sheet {name}"),
        // The tracing paper over a drawing goes with it.
        Edit::PlaceSheet { .. } => "puts the drawing on another plane".into(),
        Edit::SetShows { beyond, hidden, .. } => beyond_the_cut(*beyond, *hidden).into(),
        Edit::TitleSheet { title: Some(_), .. } => "sets the title block".into(),
        Edit::TitleSheet { title: None, .. } => "takes off the title block".into(),
        Edit::SetLayer { def, .. } => {
            if made.contains(&&*def.name) {
                return None;
            }
            format!("changes the layer {}", def.name)
        }
        Edit::DeleteLayer { .. } => "removes a layer".into(),
        Edit::LeaveOut { .. } => "changes what a view leaves out".into(),
        Edit::HideLayers { .. } | Edit::SetAside { .. } | Edit::MarkSolids { .. } => {
            "changes what the drawing hides".into()
        }
        Edit::AddPrint { def, .. } => format!("makes the print look {}", def.name),
        Edit::SetPrint { def, .. } => format!("changes the print look {}", def.name),
        Edit::DeletePrint { .. } => "removes a print look".into(),
        Edit::AddEye { def, .. } => {
            let kind = if def.walk.is_some() { "walk" } else { "view" };
            format!("keeps the {kind} {}", def.name)
        }
        Edit::SetEye { def, .. } => format!("changes the kept view {}", def.name),
        Edit::DeleteEye { .. } => "removes a kept view".into(),
        Edit::MoveEye { .. } => "sorts the kept views".into(),
        Edit::AddType { def, .. } => format!("keeps the part type {}", def.name),
        Edit::SetType { def, .. } => format!("changes {} for the next part", def.name),
        Edit::AddMaterial { def, .. } => format!("makes the material {}", def.name),
        Edit::SetMaterial { def, .. } => {
            format!("changes the material {} and all that is of it", def.name)
        }
        Edit::DeleteMaterial { .. } => "removes a material".into(),
        Edit::AddLevel { def, .. } => format!("names the level {}", def.name),
        Edit::SetLevel { def, .. } => format!("changes the level {}", def.name),
        Edit::DeleteLevel { .. } => "removes a level".into(),
        Edit::AddLineType { def, .. } => format!("keeps the line type {}", def.name),
        Edit::SetLineType { def, .. } => format!("changes the line type {}", def.name),
        Edit::DeleteLineType { .. } => "removes a line type".into(),
        Edit::AddGrid { def, .. } | Edit::SetGrid { def, .. } => {
            format!("the grid has {} lines across and {} up", def.across.len(), def.up.len())
        }
        Edit::DeleteGrid { .. } => "removes the grid".into(),
        Edit::AddRecipe { def, .. } => format!("keeps the recipe {}", def.name),
        Edit::SetRecipe { def, .. } => format!("changes the recipe {}", def.name),
        Edit::DeleteRecipe { .. } => "removes a recipe".into(),
        Edit::PrintIn { print, .. } => printed(print.is_some()).into(),
        Edit::LegendSheet { legend, .. } => explained(*legend).into(),
        Edit::ListParts { of, at, .. } => listed(&list::kind(of).to_ascii_lowercase(), at.is_some()),
        Edit::SetFamily { .. } => "changes the named values or types of the block".into(),
        Edit::FitView { .. } => "gives a copy another type or other values".into(),
        Edit::Resize { .. } => "shows a drawing at another size or mirrored".into(),
        Edit::ShowWithin { .. } => "changes which part of its drawing a view shows".into(),
        Edit::TitleView { titled, .. } => entitled(*titled).into(),
    })
}

fn filed(folder: Option<&str>) -> String {
    folder.map_or("takes the sheet out of its folder".into(), |folder| format!("puts the sheet in the folder {folder}"))
}

fn explained(legend: bool) -> &'static str {
    if legend { "stands a legend on the sheet" } else { "takes off the legend" }
}

fn printed(look: bool) -> &'static str {
    if look { "prints the sheet in that look" } else { "prints the sheet as drawn" }
}

fn entitled(titled: bool) -> &'static str {
    if titled { "writes a view's name and scale under it" } else { "takes the title off a view" }
}

fn beyond_the_cut(beyond: bool, hidden: bool) -> &'static str {
    match (beyond, hidden) {
        (true, true) => "shows what lies beyond the cut, and shows hidden lines",
        (true, false) => "shows what lies beyond the cut, without hidden lines",
        (false, _) => "shows the cut alone",
    }
}

fn listed(what: &str, on: bool) -> String {
    if on { format!("lists the {what} on the sheet") } else { format!("takes the list of {what} off the sheet") }
}
