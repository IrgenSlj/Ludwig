//! Who has to say yes to a call: what takes something out of the project, and what stays on the drawing it is made on.

use ludwig_book::edit::Edit;
use ludwig_book::model::SheetId;

/// Whether one row's edits take something out ([`super::Proposal::deletes`]).
pub(super) fn deletes(edits: &[Edit]) -> bool {
    let gives_way = |on: &SheetId| {
        let makes = |e: &Edit| matches!(e, Edit::Add { sheet, .. } | Edit::RebuildPath { sheet, .. } if sheet == on);
        edits.iter().any(makes)
    };
    edits.iter().any(|e| if let Edit::Delete { sheet, .. } = e { !gives_way(sheet) } else { takes_out(e) })
}

/// Whether a row takes out nothing but what the rows before it in the same call made: then nothing of the project goes.
pub(super) fn only_takes(edits: &[Edit], made: &[Vec<String>]) -> bool {
    let new = |id: &str| made.iter().flatten().any(|m| m == id);
    edits.iter().all(|edit| match edit {
        Edit::Delete { sheet, id, .. } => new(&id.0) || new(&sheet.0),
        // One of its places may go.
        Edit::DeletePart { id, .. } | Edit::SetPart { id, .. } => new(&id.0),
        Edit::DeleteSheet { sheet } | Edit::KeepOutlines { sheet } => new(&sheet.0),
        edit => !takes_out(edit),
    })
}

/// Whether an edit by itself takes something out. Every edit is named, so the compiler asks about a new one.
fn takes_out(edit: &Edit) -> bool {
    match edit {
        Edit::Delete { .. }
        | Edit::DeletePart { .. }
        | Edit::DeleteSheet { .. }
        | Edit::KeepOutlines { .. }
        | Edit::DeleteLayer { .. }
        | Edit::DeletePrint { .. }
        | Edit::DeleteEye { .. }
        | Edit::DeleteMaterial { .. }
        | Edit::DeleteLevel { .. }
        | Edit::DeleteLineType { .. }
        | Edit::DeleteGrid { .. }
        | Edit::DeleteRecipe { .. } => true,
        Edit::AddSheet { .. }
        | Edit::AddView { .. }
        | Edit::StandView { .. }
        | Edit::Below { .. }
        | Edit::Sun { .. }
        | Edit::Hang { .. }
        | Edit::SetShows { .. }
        | Edit::HideLayers { .. }
        | Edit::SetAside { .. }
        | Edit::MarkSolids { .. }
        | Edit::RenameSheet { .. }
        | Edit::FileSheet { .. }
        | Edit::SetHome { .. }
        | Edit::PlaceSheet { .. }
        | Edit::SheetState { .. }
        | Edit::MoveSheet { .. }
        | Edit::TurnSheet { .. }
        | Edit::StyleSheet { .. }
        | Edit::ScaleSheet { .. }
        | Edit::TitleSheet { .. }
        | Edit::SetFamily { .. }
        | Edit::FitView { .. }
        | Edit::Add { .. }
        | Edit::Place { .. }
        | Edit::Reshape { .. }
        | Edit::RebuildPath { .. }
        | Edit::Restyle { .. }
        | Edit::Raise { .. }
        | Edit::Lower { .. }
        | Edit::Refill { .. }
        | Edit::Recut { .. }
        | Edit::Above { .. }
        | Edit::Retext { .. }
        | Edit::AddPart { .. }
        | Edit::SetPart { .. }
        | Edit::AddLayer { .. }
        | Edit::SetLayer { .. }
        | Edit::AddPrint { .. }
        | Edit::SetPrint { .. }
        | Edit::AddEye { .. }
        | Edit::SetEye { .. }
        | Edit::MoveEye { .. }
        | Edit::AddType { .. }
        | Edit::SetType { .. }
        | Edit::AddMaterial { .. }
        | Edit::SetMaterial { .. }
        | Edit::AddLevel { .. }
        | Edit::SetLevel { .. }
        | Edit::AddLineType { .. }
        | Edit::SetLineType { .. }
        | Edit::AddGrid { .. }
        | Edit::SetGrid { .. }
        | Edit::AddRecipe { .. }
        | Edit::SetRecipe { .. }
        // What is taken away is only that it came of a recipe.
        | Edit::AddUse { .. }
        | Edit::SetUse { .. }
        | Edit::DeleteUse { .. }
        | Edit::PrintIn { .. }
        | Edit::LegendSheet { .. }
        | Edit::ListParts { .. }
        | Edit::Lay { .. }
        | Edit::Tie { .. }
        | Edit::MarkItem { .. }
        | Edit::MarkPart { .. }
        | Edit::Lift { .. }
        | Edit::LeaveOut { .. }
        | Edit::ShowWithin { .. }
        | Edit::TitleView { .. }
        | Edit::TurnOver { .. }
        | Edit::Resize { .. } => false,
    }
}

/// Whether an edit makes, moves or restyles marks on `sheet`, sets that sheet up, or makes a new part of it, a new
/// figure, a layer, a print look or a kept view. Every edit is named, so the compiler asks about a new one.
pub(super) fn drafts_on(edit: &Edit, on: &SheetId) -> bool {
    match edit {
        Edit::Add { sheet, .. }
        | Edit::Place { sheet, .. }
        | Edit::Delete { sheet, .. }
        | Edit::MoveSheet { sheet, .. }
        | Edit::DeleteSheet { sheet }
        | Edit::KeepOutlines { sheet }
        | Edit::SheetState { sheet, .. }
        | Edit::Reshape { sheet, .. }
        | Edit::RebuildPath { sheet, .. }
        | Edit::Restyle { sheet, .. }
        | Edit::Refill { sheet, .. }
        | Edit::Recut { sheet, .. }
        | Edit::Retext { sheet, .. }
        | Edit::Above { sheet, .. }
        | Edit::Raise { sheet, .. }
        | Edit::Lower { sheet, .. }
        | Edit::StyleSheet { sheet, .. }
        | Edit::ScaleSheet { sheet, .. }
        | Edit::SetShows { sheet, .. }
        | Edit::HideLayers { sheet, .. }
        | Edit::SetAside { sheet, .. }
        | Edit::MarkSolids { sheet, .. }
        | Edit::StandView { sheet, .. }
        | Edit::RenameSheet { sheet, .. }
        | Edit::FileSheet { sheet, .. }
        | Edit::TitleSheet { sheet, .. }
        | Edit::Lay { sheet, .. }
        | Edit::Tie { sheet, .. }
        | Edit::MarkItem { sheet, .. }
        | Edit::Lift { sheet, .. }
        | Edit::LeaveOut { sheet, .. }
        | Edit::ShowWithin { sheet, .. }
        | Edit::TitleView { sheet, .. }
        | Edit::Resize { sheet, .. }
        | Edit::TurnOver { sheet, .. }
        | Edit::LegendSheet { sheet, .. }
        | Edit::ListParts { sheet, .. }
        | Edit::SetFamily { sheet, .. }
        | Edit::FitView { sheet, .. }
        | Edit::PrintIn { sheet, .. } => sheet == on,
        // A new part leaves every sheet as it is, and so does a new figure or page.
        Edit::AddPart { def, .. } => def.of == *on,
        // A part made with others may be of another figure than they are.
        Edit::SetPart { .. } | Edit::MarkPart { .. } | Edit::DeletePart { .. } => true,
        Edit::AddSheet { .. } | Edit::AddView { .. } => true,
        // The layers and the print looks are the project's: what their look reaches is told ([`Reach`]).
        Edit::AddLayer { .. } | Edit::SetLayer { .. } | Edit::DeleteLayer { .. } => true,
        Edit::AddPrint { .. } | Edit::SetPrint { .. } | Edit::DeletePrint { .. } => true,
        // So are the kept views, which no sheet shows.
        Edit::AddEye { .. } | Edit::SetEye { .. } | Edit::DeleteEye { .. } | Edit::MoveEye { .. } => true,
        Edit::AddType { .. } | Edit::SetType { .. } => true,
        // And the materials, which the hatch of a cut goes by.
        Edit::AddMaterial { .. } | Edit::SetMaterial { .. } | Edit::DeleteMaterial { .. } => true,
        // And the levels, which the parts stand on.
        Edit::AddLevel { .. } | Edit::SetLevel { .. } | Edit::DeleteLevel { .. } => true,
        // And the line types it keeps, which change no line that is drawn.
        Edit::AddLineType { .. } | Edit::SetLineType { .. } | Edit::DeleteLineType { .. } => true,
        // And the grid, which every plan shows.
        Edit::AddGrid { .. } | Edit::SetGrid { .. } | Edit::DeleteGrid { .. } => true,
        // And the recipes, which change nothing until one is run.
        Edit::AddRecipe { .. } | Edit::SetRecipe { .. } | Edit::DeleteRecipe { .. } => true,
        Edit::AddUse { .. } | Edit::SetUse { .. } | Edit::DeleteUse { .. } => true,
        // A drawing goes to another plane with the tracing paper over it.
        Edit::PlaceSheet { .. } => true,
        // How a sheet is framed on the screen, and whether it is paper or a trace, is the person's.
        Edit::SetHome { .. } | Edit::TurnSheet { .. } | Edit::Below { .. } | Edit::Sun { .. } | Edit::Hang { .. } => {
            false
        }
    }
}
