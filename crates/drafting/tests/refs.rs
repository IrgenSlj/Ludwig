//! References resolved on the sheet's curves, and the batch that builds lines and polylines from them.

mod rig;

use ludwig_drafting::refs::{self, Fault, Ref, TOL};
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::Refused;
use ludwig_plane::snap::On;
use ludwig_sketchbook::edit::{self, Edit, History, Stamp};
use ludwig_sketchbook::model::{ItemId, Place};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, on, typed};

#[test]
fn a_reference_to_a_curve_gone_does_not_resolve() {
    let r = Rig::new(Catalogue::pad());
    let gone = Ref::On(On::Middle { curve: on("door", 0) });
    let batch = [typed()[0].clone(), gone];
    assert_eq!(refs::polyline(&r.curves(), &batch, false, TOL), Err(Fault::Unresolved(1)));
    assert_eq!(refs::polyline(&r.curves(), &batch[..1], false, TOL), Err(Fault::TooFew));
}

#[test]
fn curves_are_read_where_their_items_lie() {
    let mut r = Rig::new(Catalogue::pad());
    let before = r.curves().resolve(&typed()[0], TOL).unwrap();
    let place = Place::translate(ludwig_sketchbook::Vec2::new(10.0, -5.0));
    let sheet = r.pad.active_sheet().clone();
    let mut book = r.pad.book().clone();
    let moved = Edit::Place { sheet, id: ItemId("wall".into()), place };
    edit::commit(&mut book, &mut History::default(), vec![moved], Stamp { nonce: 2, at_ms: 2 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    let after = r.curves().resolve(&typed()[0], TOL).unwrap();
    assert_eq!(after, place.apply(before));
}

#[test]
fn a_zero_length_segment_is_refused() {
    let r = Rig::new(Catalogue::pad());
    let twice = [typed()[0].clone(), typed()[0].clone()];
    let refused = Fault::Refused(Refused { span: 0, why: Refusal::Degenerate });
    assert_eq!(refs::polyline(&r.curves(), &twice, false, TOL), Err(refused));
    assert_eq!(refs::lines(&mut r.curves(), &twice, || ItemId("x".into()), TOL).unwrap_err(), refused);
}
