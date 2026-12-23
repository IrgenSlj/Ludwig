//! What a proposal says it reaches (L5): the edges it moves, the solids made from them and the other sheets that show
//! them.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::Vec2;
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Definition, How, ItemId, PartId, Place, SheetKind, View};
use ludwig_book::reach::Reach;
use ludwig_sketchbook::pad::{PadError, Proposal, ProposalRefusal};

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

/// The flat frame standing six times, shown on the rig's page and on "details"; "notes" shows nothing.
fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let page = r.pad.active_sheet().clone();
    let anchor = r.sheet().head.anchor.clone();
    assert!(!matches!(anchor, Anchor::View { .. }));
    let mut edits = Vec::new();
    for id in ["notes", "details"] {
        edits.push(Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor: anchor.clone() });
    }
    for (sheet, scale) in [(&page, 50.0), (&sid("details"), 10.0)] {
        let body = Body::View(View {
            of: sid("frame"),
            scale,
            without: vec![],
            within: None,
            copy: false,
            mirrored: false,
            fit: Default::default(),
        });
        edits.push(Edit::Add { sheet: sheet.clone(), id: iid(&format!("view-{}", sheet.0)), pen, layer: None, body });
    }
    commit(&mut r, edits);
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let origins: Vec<String> = (0..6).map(|n| format!("[{},0,0]", n * 1350)).collect();
    let args = format!(r#"{{"outline":"outline","depth":90,"name":"Frame","origins":[{}]}}"#, origins.join(","));
    approve(&mut r, "extrude", &args);
    r
}

fn propose<'a>(r: &'a mut Rig, row: &str, args: &str) -> &'a Proposal {
    r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap()
}

fn approve(r: &mut Rig, row: &str, args: &str) -> Reach {
    let made = propose(r, row, args);
    let (base, id, reach) = (made.base, made.id.clone(), made.reach.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    reach
}

type Named<T> = Vec<(T, usize)>;

/// The edges it moves, the solids it changes with their places, and the other sheets.
fn told(reach: &Reach) -> (Named<String>, Named<&str>, Vec<&str>) {
    let r = reach;
    (
        r.edges.iter().map(|(s, key)| (format!("{}/{}", s.0, key.item.0), key.span)).collect(),
        r.parts.iter().map(|p| (p.name.as_str(), p.places)).collect(),
        r.sheets.iter().map(|s| s.0.as_str()).collect(),
    )
}

const WIDER: &str = r#"{"edges":[{"item":"opening","span":1},{"item":"opening","span":3}],"by":10}"#;

#[test]
fn a_wider_opening_names_its_two_jambs_the_six_frames_and_both_pages() {
    let mut r = rig();
    let named = ["frame", "sill", "notes", "details"];
    let page = r.pad.book().sheets.iter().map(|s| s.id().0).find(|id| !named.contains(&id.as_str())).unwrap();
    let proposal = propose(&mut r, "move_edge", WIDER);
    let (edges, parts, sheets) = told(&proposal.reach);
    // The sill and the head only get longer: they are not among the edges it moves.
    assert_eq!(edges, [("frame/opening".to_owned(), 1), ("frame/opening".to_owned(), 3)]);
    assert_eq!(parts, [("Frame", 6)]);
    assert_eq!(sheets, [page.as_str(), "details"]);
    let says = proposal.summary("move_edge", "frame");
    assert!(says.contains("moves 2 edges, changes the solid Frame in 6 places, shows on 2 other sheets"), "{says}");
    let text = json::to_string(proposal);
    let edge = |n: usize| format!(r#"{{"sheet":"frame","item":"opening","span":{n}}}"#);
    assert!(text.contains(&format!(r#""reach":{{"edges":[{},{}],"parts":[{{"id":""#, edge(1), edge(3))), "{text}");
    assert!(text.contains(r#""name":"Frame","places":6}],"sheets":["#), "{text}");
}

#[test]
fn a_hand_edit_makes_it_stale() {
    let mut r = rig();
    let made = propose(&mut r, "move_edge", WIDER);
    let (base, id) = (made.base, made.id.clone());
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":false}"#);
    let refused = r.pad.commit_proposal(base, &id).unwrap_err();
    assert!(matches!(refused, PadError::Proposal(ProposalRefusal::Stale)), "{refused:?}");
}

#[test]
fn only_what_is_made_from_the_changed_path_is_reached() {
    let mut r = rig();
    // A mark in the figure that no solid is made from: both pages show it, no edge moved.
    let line = approve(&mut r, "line", r#"{"refs":[[300,300],[500,300]]}"#);
    let (edges, parts, sheets) = told(&line);
    assert!(edges.is_empty() && parts.is_empty(), "{edges:?} {parts:?}");
    assert_eq!(sheets.len(), 2);
    // On a page that no other shows, nothing is reached and the record says nothing of it.
    r.cmd(r#"{"do":"select","sheet":"notes"}"#);
    let note = propose(&mut r, "line", r#"{"refs":[[0,0],[10,0]]}"#);
    assert!(note.reach.is_empty());
    assert!(!json::to_string(note).contains("reach"));
}

#[test]
fn a_move_deletion_or_new_depth_reaches_the_solid() {
    let mut r = rig();
    let before = r.pad.book().clone();
    let on = sid("frame");
    let after = |r: &mut Rig, edits: Vec<Edit>| {
        commit(r, edits);
        let after = r.pad.book().clone();
        r.pad.command(ludwig_sketchbook::pad::Command::Load { book: before.to_json() }).unwrap();
        Reach::between(&before, &after, &on)
    };
    // Moved whole along x: the uprights leave their lines, the sill and the head slide on theirs.
    let place = Place::translate(Vec2::new(5.0, 0.0));
    let moved = after(&mut r, vec![Edit::Place { sheet: on.clone(), id: iid("outline"), place }]);
    let (edges, parts, _) = told(&moved);
    assert_eq!(edges.iter().map(|(_, span)| *span).collect::<Vec<_>>(), [1, 3]);
    assert_eq!(parts, [("Frame", 6)]);
    // Gone: nothing moved, yet the solid has lost its hole.
    let gone = after(&mut r, vec![Edit::Delete { sheet: on.clone(), id: iid("opening") }]);
    assert_eq!(told(&gone), (vec![], vec![("Frame", 6)], told(&moved).2));
    let part = before.parts[0].clone();
    let def = Definition { how: How::Depth(60.0), ..part.def.clone() };
    let thinner = after(&mut r, vec![Edit::SetPart { id: PartId(part.meta.id.clone()), def }]);
    assert_eq!(told(&thinner), (vec![], vec![("Frame", 6)], vec![]));
    let whole = after(&mut r, vec![Edit::DeleteSheet { sheet: on.clone() }]);
    assert_eq!(told(&whole), (vec![], vec![("Frame", 6)], told(&moved).2));
}
