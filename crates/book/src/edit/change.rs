//! One edit as the change it makes: a line for each kind, worked out in `heads`, `items` or `named`.

use super::index::Index;
use super::writer::Writer;
use super::{Change, Edit, EditError, Stamp};
use crate::model::Book;

pub(super) fn change_for(book: &Book, index: &mut Index, edit: Edit, stamp: Stamp) -> Result<Change, EditError> {
    let mut w = Writer { book, index, stamp };
    match edit {
        Edit::AddSheet { id, name, kind, anchor } => w.add_sheet(&id, name, kind, anchor),
        Edit::AddView { id, name, frame, shows } => w.add_view(&id, name, frame, shows),
        Edit::SetShows { sheet, beyond, hidden } => w.set_shows(&sheet, beyond, hidden),
        Edit::RenameSheet { sheet, name } => w.rename_sheet(&sheet, name),
        Edit::SetHome { sheet, home } => w.set_home(&sheet, home),
        Edit::DeleteSheet { sheet } => w.delete_sheet(&sheet),
        Edit::KeepOutlines { sheet } => w.keep_outlines(&sheet),
        Edit::PlaceSheet { sheet, frame } => w.place_sheet(&sheet, frame),
        Edit::SheetState { sheet, hidden, locked, opacity } => w.sheet_state(&sheet, hidden, locked, opacity),
        Edit::MoveSheet { sheet, above } => w.move_sheet(&sheet, above.as_ref()),
        Edit::TurnSheet { sheet, kind } => w.turn_sheet(&sheet, kind),
        Edit::StyleSheet { sheet, paper, veil, edge, rect } => w.style_sheet(&sheet, paper, veil, edge, rect),
        Edit::ScaleSheet { sheet, scale } => w.scale_sheet(&sheet, scale),
        Edit::TitleSheet { sheet, title } => w.title_sheet(&sheet, title),
        Edit::PrintIn { sheet, print } => w.print_in(&sheet, print),
        Edit::LegendSheet { sheet, legend } => w.legend_sheet(&sheet, legend),
        Edit::ListParts { sheet, of, at } => w.list_parts(&sheet, of, at),
        Edit::SetFamily { sheet, family } => w.set_family(&sheet, family),

        Edit::Add { sheet, id, pen, layer, body } => w.add(&sheet, &id, pen, layer, body),
        Edit::Delete { sheet, id } => w.delete(&sheet, &id),
        Edit::Place { sheet, id, place } => w.place(&sheet, &id, place),
        Edit::Reshape { sheet, id, path } => w.reshape(&sheet, &id, path),
        Edit::RebuildPath { sheet, id, path, kept, .. } => w.rebuild_path(&sheet, &id, path, &kept),
        Edit::Restyle { sheet, id, pen } => w.restyle(&sheet, &id, pen),
        Edit::Raise { sheet, id } => w.raise(&sheet, &id),
        Edit::Lower { sheet, id } => w.lower(&sheet, &id),
        Edit::Above { sheet, id, of } => w.above(&sheet, &id, &of),
        Edit::Refill { sheet, id, fill } => w.refill(&sheet, &id, fill),
        Edit::Recut { sheet, id, hatch } => w.recut(&sheet, &id, hatch),
        Edit::Retext { sheet, id, text, extent } => w.retext(&sheet, &id, text, extent),
        Edit::Lay { sheet, id, layer, own } => w.lay(&sheet, &id, layer, own),
        Edit::Tie { sheet, id, group } => w.tie(&sheet, &id, group),
        Edit::LeaveOut { sheet, id, without } => w.leave_out(&sheet, &id, without),
        Edit::ShowWithin { sheet, id, within } => w.show_within(&sheet, &id, within),
        Edit::TitleView { sheet, id, titled } => w.title_view(&sheet, &id, titled),
        Edit::TurnOver { sheet, id, place } => w.turn_over(&sheet, &id, place),
        Edit::Resize { sheet, id, scale, mirrored, place } => w.resize(&sheet, &id, scale, mirrored, place),
        Edit::FitView { sheet, id, fit } => w.fit_view(&sheet, &id, fit),

        Edit::AddPart { id, def } => w.add_part(&id, def),
        Edit::SetPart { id, def } => w.set_part(&id, def),
        Edit::DeletePart { id } => w.delete_part(&id),
        Edit::AddLayer { id, def } => w.add_layer(&id, def),
        Edit::SetLayer { id, def } => w.set_layer(&id, def),
        Edit::DeleteLayer { id } => w.delete_layer(&id),
        Edit::AddPrint { id, def } => w.add_print(&id, def),
        Edit::SetPrint { id, def } => w.set_print(&id, def),
        Edit::DeletePrint { id } => w.delete_print(&id),
        Edit::AddEye { id, def } => w.add_eye(&id, def),
        Edit::SetEye { id, def } => w.set_eye(&id, def),
        Edit::DeleteEye { id } => w.delete_eye(&id),
        Edit::AddType { id, def } => w.add_type(&id, def),
        Edit::SetType { id, def } => w.set_type(&id, def),
        Edit::AddLevel { id, def } => w.add_level(&id, def),
        Edit::SetLevel { id, def } => w.set_level(&id, def),
        Edit::DeleteLevel { id } => w.delete_level(&id),
        Edit::AddGrid { id, def } => w.add_grid(&id, def),
        Edit::SetGrid { id, def } => w.set_grid(&id, def),
        Edit::DeleteGrid { id } => w.delete_grid(&id),
    }
}
