//! Offline agent conformance over the real drafting catalogue, writer and history: the same tests on the port over a
//! pad and on the port that asks an open page.

use ludwig_agent::pad::PadDocument;
use ludwig_agent::page::{Page, PageDocument};
use ludwig_agent::port::{Document, Proposed, Query, Refusal, Scope};
use ludwig_agent::tools::{CallError, Table};
use ludwig_book::model::{Body, SheetKind};
use ludwig_sketchbook::pad::{Command, Config, Pad, Relayer};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};

pub fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    pad
}

pub fn line(length: f64, check: f64) -> Value {
    json!({"id": "line", "args": {"refs": [[0, 0], [length, 0]]}, "checks": [{"item": 0, "length": check}]})
}

/// A page in this process: it holds the pad and answers at once.
pub struct Open(pub Pad);

impl Page for Open {
    fn ask(&mut self, question: &str) -> Result<String, Refusal> {
        Ok(self.0.answer(question).0)
    }

    fn rest(&mut self, _: u32) -> bool {
        false
    }
}

/// A port, and the hand on the same drawing.
pub trait Desk: Document {
    fn pad(&mut self) -> &mut Pad;
}

impl Desk for PadDocument<'_> {
    fn pad(&mut self) -> &mut Pad {
        self.pad_mut()
    }
}

impl Desk for PageDocument<Open> {
    fn pad(&mut self) -> &mut Pad {
        &mut self.page_mut().0
    }
}

fn on_both(test: impl Fn(&mut dyn Desk)) {
    test(&mut PadDocument::new(&mut pad()));
    test(&mut PageDocument::new(Open(pad()), pad()));
}

fn items(doc: &mut dyn Desk) -> Value {
    doc.inspect(Query::Items { offset: 0 }).unwrap().record["rows"].clone()
}

pub fn scope(doc: &mut dyn Desk) -> Scope {
    doc.inspect(Query::Sheets { offset: 0 }).unwrap().scope
}

fn new_sheet(doc: &mut dyn Desk) {
    doc.pad().command(Command::NewSheet { name: "Overlay".into(), kind: SheetKind::Trace }).unwrap();
}

#[test]
fn a_scripted_line_is_inspected_proposed_approved_committed_and_undone() {
    on_both(|doc| {
        let fixture: Value = serde_json::from_str(include_str!("../../../../fixtures/agent/line.json")).unwrap();
        let inspected = doc.inspect(Query::Items { offset: 0 }).unwrap();
        let scope = inspected.scope;
        assert_eq!(scope.sheet, fixture["expect"]["sheet"].as_str().unwrap());
        assert_eq!(inspected.record["active"]["units"], fixture["expect"]["units"]);
        assert_eq!(inspected.record["rows"], json!([]));
        let start = doc.pad().book().to_json();
        let row = fixture["request"]["id"].as_str().unwrap();
        assert!(doc.rows().iter().any(|entry| entry.id == row));

        let proposal = doc.propose(&scope, &fixture["request"]).unwrap();
        assert_eq!(doc.pad().book().to_json(), start);
        assert_eq!(doc.pad().revision(), scope.revision);
        // The test host examines the proposal and sends its exact identity as the approval.
        let approve = |p: &Proposed| {
            assert_eq!(p.scope, scope);
            assert_eq!(p.record["sheet"], fixture["expect"]["sheet"]);
            assert_eq!(p.record["checks"][0]["is"], fixture["expect"]["length"]);
            assert_eq!(p.record["checks"][0]["ok"], true);
            p.ok.then(|| (p.scope.clone(), p.id.clone()))
        };
        let (approved_scope, approved_id) = approve(&proposal).unwrap();
        assert_eq!(doc.commit(&approved_scope, &approved_id).unwrap(), scope.revision + 1);
        let id = proposal.record["made"][0]["id"].as_str().unwrap();
        let drawn =
            json!([{"id": id, "kind": "path", "shape": "line", "from": [10, 20], "to": [40, 60], "length": 50}]);
        assert_eq!(items(doc), drawn);
        let measured = doc.inspect(Query::Item { id }).unwrap();
        assert_eq!(measured.scope.revision, scope.revision + 1);
        assert_eq!(measured.record["geometry"]["length"], fixture["expect"]["length"]);
        assert_eq!(measured.record["geometry"]["bounds"], fixture["expect"]["bounds"]);
        let saved = ludwig_book::model::Book::from_json(&doc.pad().book().to_json()).unwrap();
        let stored = ludwig_book::inspect::item(&saved, &scope.sheet, id).unwrap().item.0;
        let Body::Path(path) = &stored.body else { panic!("Line must keep an analytic path") };
        let coords = |p: ludwig_sketchbook::Point2| json!([p.x, p.y]);
        let refs = &fixture["request"]["args"]["refs"];
        assert_eq!(coords(path.path.start()), refs[0]);
        assert_eq!(coords(path.path.end()), refs[1]);
        assert_eq!(path.path.curves().len(), 1);

        doc.pad().command(Command::Undo).unwrap();
        assert_eq!(doc.pad().revision(), scope.revision + 2);
        assert_eq!(items(doc), json!([]));
        assert_eq!(doc.inspect(Query::Item { id }).unwrap_err().code, "no_item");
        doc.pad().command(Command::Undo).unwrap();
        assert_eq!(doc.pad().revision(), scope.revision + 2);
    });
}

#[test]
fn the_rows_are_the_callable_catalogue() {
    on_both(|doc| {
        let rows = doc.rows();
        let ids: Vec<_> = rows.iter().map(|r| r.id).collect();
        let described: Vec<_> = ludwig_drafting::ARGUMENTS.rows.iter().map(|r| r.id).collect();
        assert_eq!(ids, described);
        let reading: Vec<_> = rows.iter().filter(|r| r.reads).map(|r| r.id).collect();
        assert_eq!(reading, ["area", "measure"]);
        let args: Value = serde_json::from_str(rows[0].example).unwrap();
        let base = scope(doc);
        let p = doc.propose(&base, &json!({"id": rows[0].id, "args": args})).unwrap();
        assert_eq!(p.record["made"][0]["length"], 3000.0);
        assert_eq!(items(doc), json!([]));
    });
}

/// A reading gives exact values in the sheet's units on the scope read, and keeps nothing: not the book, not the
/// revision, not the connection's proposal. It is refused on a stale scope, and a reading is never proposed.
#[test]
fn a_measure_reads_exact_values_and_keeps_the_proposal() {
    on_both(|doc| {
        let room = json!({"id": "rectangle", "args": {"corners": [[0, 0], [200, 100]]}});
        let base = scope(doc);
        let p = doc.propose(&base, &room).unwrap();
        doc.commit(&p.scope, &p.id).unwrap();
        let base = scope(doc);
        let pending = doc.propose(&base, &line(3000.0, 3000.0)).unwrap();
        let book = doc.pad().book().to_json();

        let m = doc.measure(&base, "area", &json!({"at": [50, 50]})).unwrap();
        assert_eq!(m.scope, base);
        let values = m.values.as_array().unwrap();
        assert_eq!(values[0], json!({"name": "area", "value": 20000.0, "units": "paper_mm^2", "method": "exact"}));
        assert_eq!(values[1], json!({"name": "perimeter", "value": 600.0, "units": "paper_mm", "method": "exact"}));
        let c = &values[2]["value"];
        assert!((c[0].as_f64().unwrap() - 100.0).abs() < 1e-9 && (c[1].as_f64().unwrap() - 50.0).abs() < 1e-9, "{c}");
        assert_eq!((doc.pad().revision(), doc.pad().book().to_json()), (base.revision, book));

        fn refused<T>(r: Result<T, ludwig_agent::port::Refusal>) -> &'static str {
            r.map(drop).unwrap_err().code
        }
        assert_eq!(refused(doc.measure(&base, "area", &json!({"at": [500, 500]}))), "refused");
        assert_eq!(refused(doc.measure(&base, "line", &json!({"refs": [[0, 0], [1, 0]]}))), "row_not_reading");
        assert_eq!(doc.commit(&base, &pending.id).unwrap(), base.revision + 1, "the proposal outlives the reading");
        let now = scope(doc);
        assert_eq!(refused(doc.propose(&now, &json!({"id": "area", "args": {"at": [50, 50]}}))), "row_reads");
        assert_eq!(refused(doc.measure(&base, "area", &json!({"at": [50, 50]}))), "stale");
    });
}

#[test]
fn an_intervening_hand_edit_refuses_propose_and_commit() {
    on_both(|doc| {
        let base = scope(doc);
        let p = doc.propose(&base, &line(3000.0, 3000.0)).unwrap();
        doc.pad().command(Command::RenameSheet { sheet: base.sheet.clone(), name: "Hand edit".into() }).unwrap();
        let after_hand = doc.pad().book().to_json();
        assert_eq!(doc.propose(&base, &line(100.0, 100.0)).unwrap_err().code, "stale");
        assert_eq!(doc.commit(&p.scope, &p.id).unwrap_err().code, "stale");
        assert_eq!(doc.pad().revision(), base.revision + 1);
        assert_eq!(doc.pad().book().to_json(), after_hand);
        assert_eq!(items(doc), json!([]));
    });
}

#[test]
fn a_same_revision_sheet_switch_refuses_propose_and_commit_over_a_saved_book() {
    // In a window the person may turn the page: page.rs holds what an agent does then.
    let mut pad = pad();
    let doc: &mut dyn Desk = &mut PadDocument::new(&mut pad);
    new_sheet(doc);
    let base = scope(doc);
    let p = doc.propose(&base, &line(3000.0, 3000.0)).unwrap();
    let before = doc.pad().book().to_json();
    doc.pad().command(Command::Select { sheet: "sheet-1".into() }).unwrap();
    let other = scope(doc);
    assert_ne!(other.sheet, base.sheet);
    assert_eq!(other.revision, base.revision);
    assert_eq!(doc.propose(&base, &line(100.0, 100.0)).unwrap_err().code, "sheet_changed");
    assert_eq!(doc.commit(&base, &p.id).unwrap_err().code, "sheet_changed");
    assert_eq!(doc.commit(&other, &p.id).unwrap_err().code, "superseded");
    assert_eq!(doc.pad().book().to_json(), before);
}

#[test]
fn a_failed_check_blocks_the_commit() {
    on_both(|doc| {
        let before = doc.pad().book().to_json();
        let base = scope(doc);
        let p = doc.propose(&base, &line(3000.0, 2999.0)).unwrap();
        assert!(!p.ok);
        assert_eq!(p.record["checks"][0]["is"], 3000.0);
        assert_eq!(doc.commit(&base, &p.id).unwrap_err().code, "check_failed");
        assert_eq!(doc.pad().revision(), base.revision);
        assert_eq!(doc.pad().book().to_json(), before);
    });
}

#[test]
fn each_refusal_names_its_kind() {
    on_both(|doc| {
        let base = scope(doc);
        let mut code = |request: Value| doc.propose(&base, &request).unwrap_err().code;
        assert_eq!(code(json!({"args": {}})), "bad_request");
        assert_eq!(code(json!({"id": "wall"})), "unknown_row");
        assert_eq!(code(json!({"id": "line", "args": {"refs": [[0, 0]]}})), "refused");
        assert_eq!(code(json!({"id": "pencil"})), "row_not_callable");
        assert_eq!(doc.commit(&base, "none").unwrap_err().code, "nothing_proposed");
    });
}

#[test]
fn a_superseded_proposal_leaves_the_new_proposal_usable() {
    on_both(|doc| {
        let base = scope(doc);
        let first = doc.propose(&base, &line(3000.0, 3000.0)).unwrap();
        let replacement = doc.propose(&base, &line(2000.0, 2000.0)).unwrap();
        assert_eq!(doc.commit(&base, &first.id).unwrap_err().code, "superseded");
        assert_eq!(doc.pad().revision(), base.revision);
        assert_eq!(items(doc), json!([]));
        assert_eq!(doc.commit(&base, &replacement.id).unwrap(), base.revision + 1);
        let id = replacement.record["made"][0]["id"].as_str().unwrap();
        let drawn =
            json!([{"id": id, "kind": "path", "shape": "line", "from": [0, 0], "to": [2000, 0], "length": 2000}]);
        assert_eq!(items(doc), drawn);
        assert_eq!(doc.inspect(Query::Item { id }).unwrap().record["geometry"]["length"], 2000.0);
    });
}

/// An inspection says what the hand did since the last one, once, and never tells the agent of its own work.
#[test]
fn an_inspection_says_what_the_hand_changed_since_the_last() {
    on_both(|doc| {
        let since = |doc: &mut dyn Desk| doc.inspect(Query::Items { offset: 0 }).unwrap().record["since"].take();
        let mine = |doc: &mut dyn Desk, length: f64| {
            let base = scope(doc);
            let p = doc.propose(&base, &line(length, length)).unwrap();
            doc.commit(&base, &p.id).unwrap();
            p.record["made"][0]["id"].clone()
        };
        // The hand draws a line through its own session, as a person's tool does.
        let by_hand = |doc: &mut dyn Desk, length: f64| {
            let request = ludwig_book::json::from_str(&line(length, length).to_string()).unwrap();
            let id = doc.pad().propose(request).unwrap().id.clone();
            let base = doc.pad().revision();
            doc.pad().commit_proposal(base, &id).unwrap();
            let sheet = doc.pad().active_sheet().clone();
            json!(doc.pad().book().sheet(&sheet).unwrap().live().last().unwrap().meta.id)
        };
        assert_eq!(since(doc), Value::Null, "nothing was read before");
        let first = mine(doc, 10.0);
        assert_eq!(since(doc), Value::Null, "the agent's own line is no news");
        let hand = by_hand(doc, 20.0);
        assert_eq!(since(doc), json!({"drawn": [hand]}));
        assert_eq!(since(doc), Value::Null, "told once");

        doc.pad().command(Command::Undo).unwrap();
        doc.pad().command(Command::Undo).unwrap();
        let mut gone = [&hand, &first];
        if gone[0].as_str() > gone[1].as_str() {
            gone.reverse();
        }
        assert_eq!(since(doc), json!({"removed": gone}));
        doc.pad().command(Command::Redo).unwrap();
        assert_eq!(since(doc), json!({"drawn": [first]}));
        let sheet = doc.pad().active_sheet().0.clone();
        new_sheet(doc);
        doc.pad().command(Command::Select { sheet }).unwrap();
        let other = doc.pad().book().sheets[1].id().0;
        assert_eq!(since(doc), json!({"sheets": [other]}));
    });
}

#[test]
fn a_committed_proposal_is_not_committed_again() {
    on_both(|doc| {
        let base = scope(doc);
        let p = doc.propose(&base, &line(3000.0, 3000.0)).unwrap();
        doc.commit(&base, &p.id).unwrap();
        assert_eq!(doc.commit(&base, &p.id).unwrap_err().code, "stale");
        let now = scope(doc);
        assert!(doc.commit(&now, &p.id).is_err());
        assert_eq!(items(doc).as_array().unwrap().len(), 1);
    });
}

/// A switch of sheets changes no revision, and still what is read is the sheet the person has in hand.
#[test]
fn a_sheet_switched_to_is_the_one_read() {
    on_both(|doc| {
        let first = scope(doc);
        let room = json!({"id": "rectangle", "args": {"corners": [[0, 0], [200, 100]]}});
        let p = doc.propose(&first, &room).unwrap();
        doc.commit(&first, &p.id).unwrap();
        new_sheet(doc);
        let other = scope(doc);
        assert_eq!(items(doc), json!([]));
        doc.pad().command(Command::Select { sheet: first.sheet.clone() }).unwrap();
        assert!(doc.measure(&other, "area", &json!({"at": [50, 50]})).is_err(), "the room is not on that one");
        let back = doc.inspect(Query::Items { offset: 0 }).unwrap();
        assert_eq!((back.scope.revision, &back.scope.sheet), (other.revision, &first.sheet));
        assert_eq!(back.record["active"]["id"], first.sheet);
        assert_eq!(back.record["rows"].as_array().unwrap().len(), 1);
    });
}

#[test]
fn a_scope_cannot_move_to_another_connection_with_the_same_pad_seed() {
    let test = |first: &mut dyn Desk, other: &mut dyn Desk| {
        let base = scope(first);
        assert_eq!(scope(other).revision, base.revision);
        assert_eq!(scope(other).sheet, base.sheet);
        assert_eq!(other.propose(&base, &line(10.0, 10.0)).unwrap_err().code, "wrong_session");
        assert_eq!(other.commit(&base, "none").unwrap_err().code, "wrong_session");
    };
    test(&mut PadDocument::new(&mut pad()), &mut PadDocument::new(&mut pad()));
    test(&mut PageDocument::new(Open(pad()), pad()), &mut PageDocument::new(Open(pad()), pad()));
}

#[test]
fn oversized_live_inspection_refuses_the_record() {
    on_both(|doc| {
        // A new name has an end; an older file may hold a longer one.
        let base = scope(doc);
        doc.pad().command(Command::RenameSheet { sheet: base.sheet, name: "wide".into() }).unwrap();
        let book = doc.pad().book().to_json().replace("\"wide\"", &format!("{:?}", "wide".repeat(9000)));
        doc.pad().command(Command::Load { book }).unwrap();
        assert_eq!(doc.inspect(Query::Items { offset: 0 }).unwrap_err().code, "record_too_large");
    });
}

/// Layers by call: one is made, drawn on by its name, and told in the lists; a name that is not there is refused.
#[test]
fn a_call_draws_on_a_layer_and_the_lists_name_it() {
    on_both(|doc| {
        let base = scope(doc);
        let walls = json!({"id": "layer", "args": {"layer": "Walls", "kind": "wall", "weight": 50}});
        let p = doc.propose(&base, &walls).unwrap();
        assert!(p.summary.contains("makes the layer Walls"), "{}", p.summary);
        doc.commit(&p.scope, &p.id).unwrap();
        let layers = doc.inspect(Query::Layers { offset: 0 }).unwrap().record;
        let row = &layers["rows"][0];
        assert_eq!((&row["name"], &row["kind"], &row["weight"]), (&json!("Walls"), &json!("wall"), &json!(50)));

        let base = scope(doc);
        let mut call = line(3000.0, 3000.0);
        call["layer"] = json!("Doors");
        assert_eq!(doc.propose(&base, &call).unwrap_err().code, "no_layer");
        call["layer"] = json!("walls");
        let p = doc.propose(&base, &call).unwrap();
        assert_eq!(p.record["layer"], "Walls");
        doc.commit(&p.scope, &p.id).unwrap();
        let list = items(doc);
        assert_eq!(list[0]["layer"], "Walls");
        let id = list[0]["id"].as_str().unwrap();
        assert_eq!(doc.inspect(Query::Item { id }).unwrap().record["item"]["layer"], "Walls");

        // What the hand changes of a layer is told by its name.
        let id = row["id"].as_str().unwrap().to_owned();
        let change = Relayer { hidden: Some(true), ..Relayer::default() };
        doc.pad().command(Command::SetLayer { layers: vec![id], change }).unwrap();
        let now = doc.inspect(Query::Items { offset: 0 }).unwrap().record;
        assert_eq!(now["since"]["layers"], json!(["Walls"]));
    });
}

/// Until 2026-12-25 these were always out of scope: the list of what a program may change had left them out.
#[test]
fn a_program_changes_the_words_of_a_text_and_cuts_a_paper() {
    on_both(|doc| {
        let run = |doc: &mut dyn Desk, id: &str, args: Value| {
            let base = scope(doc);
            let p = doc.propose(&base, &json!({"id": id, "args": args})).unwrap_or_else(|e| panic!("{id}: {e:?}"));
            doc.commit(&p.scope, &p.id).unwrap();
            p.record
        };
        let text = run(doc, "text", json!({"start": [0, 0], "text": "Kitchen", "height": 5}))["made"][0]["id"].clone();
        run(doc, "text", json!({"item": text, "text": "Bath"}));
        run(doc, "cut_paper", json!({"refs": [[0, 0], [100, 0], [100, 60], [0, 60]]}));
        run(doc, "scissors", json!({"refs": [[30, -5], [30, 65]]}));
    });
}

/// The grid is laid by one call and read with the levels, each line by the name a call changes it by.
#[test]
fn a_program_lays_the_grid_and_reads_it() {
    on_both(|doc| {
        for args in [
            json!({"steps_across": "2x6000", "steps_up": "5000", "corner": [100, 0]}),
            json!({"grid_line": "B", "held": true}),
        ] {
            let base = scope(doc);
            let p = doc.propose(&base, &json!({"id": "grid", "args": args})).unwrap();
            doc.commit(&p.scope, &p.id).unwrap();
        }
        let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
        let read = table.call(&mut *doc, "inspect", &json!({"what": "levels"})).ok().unwrap();
        let across = json!([{"grid_line": "1", "stands": 0.0}, {"grid_line": "2", "stands": 6000.0}, {"grid_line": "3", "stands": 12000.0}]);
        let up = json!([{"grid_line": "A", "stands": 0.0}, {"grid_line": "B", "stands": 5000.0, "held": true}]);
        assert_eq!(read["record"]["grid"], json!({"corner": [100.0, 0.0], "across": across, "up": up}));
    });
}

/// One question finds parts for a program, with the places that answer it; the levels are a list of their own.
#[test]
fn a_program_asks_for_parts_and_reads_the_levels() {
    on_both(|doc| {
        let run = |doc: &mut dyn Desk, id: &str, args: Value| {
            let base = scope(doc);
            let p = doc.propose(&base, &json!({"id": id, "args": args})).unwrap();
            doc.commit(&p.scope, &p.id).unwrap();
        };
        doc.pad().command(Command::NewFigure { name: "Plan".into() }).unwrap();
        run(doc, "rectangle", json!({"corners": [[0, 0], [300, 300]]}));
        let outline = items(doc)[0]["id"].clone();
        let origins = json!([[0, 0, 0], [0, 0, 3000]]);
        run(doc, "extrude", json!({"outline": outline, "depth": 2500, "name": "Post", "origins": origins}));
        run(doc, "level", json!({"name": "First", "level": 3000}));
        run(doc, "level", json!({"name": "Ground", "level": 0}));
        let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
        let mut ask = |asked: Value| table.call(&mut *doc, "inspect", &asked);
        let levels = ask(json!({"what": "levels"})).ok().unwrap()["record"]["rows"].clone();
        assert_eq!((&levels[1]["name"], &levels[1]["height"]), (&json!("First"), &json!(3000.0)));
        assert!(ask(json!({"what": "levels"})).ok().unwrap()["record"].get("grid").is_none(), "none is laid yet");
        let parts = |answer: Value| answer["record"]["rows"].clone();
        let up = parts(ask(json!({"what": "parts", "asks": {"level": "First", "role": null}})).ok().unwrap());
        assert_eq!((&up[0]["name"], &up[0]["answers"]), (&json!("Post"), &json!([1])));
        assert_eq!(up.as_array().unwrap().len(), 1);
        assert_eq!(parts(ask(json!({"what": "parts", "asks": {"role": "door"}})).ok().unwrap()), json!([]));
        assert!(parts(ask(json!({"what": "parts"})).ok().unwrap())[0].get("answers").is_none());
        for wrong in [json!({"what": "parts", "asks": {"colour": "red"}}), json!({"what": "items", "asks": {}})] {
            let Err(CallError::Refused(refusal)) = ask(wrong) else { panic!() };
            assert_eq!(refusal.code, "bad_arguments");
        }
    });
}

/// The owner's "all lines, of those the red, of those the dashed" by one call (G7b).
#[test]
fn a_program_asks_for_the_items_that_are_what_it_says() {
    on_both(|doc| {
        let run = |doc: &mut dyn Desk, id: &str, args: Value| {
            let base = scope(doc);
            let p = doc.propose(&base, &json!({"id": id, "args": args})).unwrap();
            doc.commit(&p.scope, &p.id).unwrap();
        };
        doc.pad().command(Command::NewFigure { name: "Second floor".into() }).unwrap();
        for y in [0, 500, 1000] {
            run(doc, "line", json!({"refs": [[0, y], [3000, y]]}));
        }
        run(doc, "circle", json!({"center": [1500, 2000], "radius": 400}));
        let ids: Vec<Value> = items(doc).as_array().unwrap().iter().map(|i| i["id"].clone()).collect();
        run(doc, "restyle", json!({"items": ids[1..3], "colour": "#A84A2C"}));
        run(doc, "restyle", json!({"items": [ids[2]], "dash": "dashed"}));

        let mut table = Table::new(&ludwig_drafting::ARGUMENTS);
        let mut ask = |asked: Value| table.call(&mut *doc, "inspect", &asked);
        let like = json!({"kind": "line", "colour": "#A84A2C", "dash": "dashed"});
        let one = ask(json!({"what": "items", "like": like})).ok().unwrap()["record"].take();
        assert_eq!(one["rows"].as_array().unwrap().len(), 1);
        assert_eq!(one["rows"][0]["id"], ids[2]);

        let all = ask(json!({"what": "items", "like": {}})).ok().unwrap()["record"].take();
        assert_eq!(all["rows"].as_array().unwrap().len(), 4);
        let kinds = json!([{"is": "line", "said": "Lines", "of": 3}, {"is": "circle", "said": "Circles", "of": 1}]);
        assert_eq!(all["narrow"]["offers"][0], json!({"by": "kind", "label": "Kind", "choices": kinds}));
        for wrong in [json!({"what": "items", "like": {"color": "red"}}), json!({"what": "layers", "like": {}})] {
            let Err(CallError::Refused(refusal)) = ask(wrong) else { panic!() };
            assert_eq!(refusal.code, "bad_arguments");
        }

        // Several values, some taken out, a size, and what is like one of them, each in one call (2.3).
        let mut left = |like: Value| {
            let rows = ask(json!({"what": "items", "like": like})).ok().unwrap()["record"]["rows"].take();
            rows.as_array().unwrap().iter().map(|r| r["id"].clone()).collect::<Vec<_>>()
        };
        let but_dashed = left(json!({"kind": ["line", "circle"], "dash": {"not": "dashed"}}));
        assert_eq!(but_dashed, [&ids[0], &ids[1], &ids[3]].map(Clone::clone));
        assert_eq!(left(json!({"length": {"to": 2600}})), [ids[3].clone()]);
        assert_eq!(left(json!({"as": ids[1]})), [ids[1].clone()]);
        assert_eq!(left(json!({"as": ids[1], "dash": ["solid", "dashed"]})), ids[1..3]);
        // The solids by the same words, each with the places that say it.
        run(doc, "extrude", json!({"outline": ids[3], "depth": 700, "name": "Post"}));
        let mut parts = |like: Value| {
            let asked = json!({"what": "parts", "like": like});
            table.call(&mut *doc, "inspect", &asked).ok().unwrap()["record"]["rows"].take()
        };
        let tall = parts(json!({"height": {"from": 600}}));
        assert_eq!((&tall[0]["name"], tall.as_array().unwrap().len()), (&json!("Post"), 1));
        assert_eq!(parts(json!({"height": {"from": 800}})), json!([]));
    });
}
