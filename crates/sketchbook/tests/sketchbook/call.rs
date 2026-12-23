//! A row's batch as a call (D5, `docs/PLANE.md` 3.2): a dry call leaves the book as it is and answers with a
//! proposal, which names what it would make, measures it and judges the checks sent with it. The commit is a second
//! call on the proposal's base, and it makes exactly what was proposed. Once the book has changed, the commit is
//! refused as stale.

use crate::rig::Rig;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{self, Anchor, Body, SheetId, SheetKind};
use ludwig_math::tol::Tol;
use ludwig_ops::table;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Check, Command, Config, Effects, PadError, ProposalRefusal, Stand};
use ludwig_sketchbook::tool::catalogue::{Call, Catalogue, Control, Entry, Kind, Plug};
use ludwig_sketchbook::tool::{Cx, Freehand, Tool};
use ludwig_sketchbook::wire::{Bridge, REFUSED};

fn freehand() -> Box<dyn Tool> {
    Box::new(Freehand::new())
}

/// `{"from": [x, y], "to": [x, y]}`: one straight path.
fn segment(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let (from, to): (Point2, Point2) =
        (f.req("from").map_err(|e| e.to_string())?, f.req("to").map_err(|e| e.to_string())?);
    let path = Path::new(from, &[Span::Line { to }], Tol::RESOLUTION).map_err(|_| "no length".to_owned())?;
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let body = Body::Path(model::Path::new(path, cx.units_per_px));
    Ok(vec![Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: None, body }])
}

/// A row that would reach past the active sheet.
fn new_sheet(_: &Value, _: &mut Cx) -> Result<Vec<Edit>, String> {
    let (id, name) = (SheetId("stray".into()), "Stray".to_owned());
    Ok(vec![Edit::AddSheet { id, name, kind: SheetKind::Paper, anchor: Anchor::PAGE }])
}

static HOST: [Entry; 3] = [
    Entry {
        id: "line",
        cmd: &table::shared::LINE,
        name: "Line",
        kind: Kind::Plug(Plug {
            id: "host_line",
            make: freehand,
            controls: &[Control::Size],
            makes: None,
            call: Some(Call::new(segment, r#"{"from":[0,0],"to":[10,0]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "polyline",
        cmd: &table::ludwig::POLYLINE,
        name: "Polyline",
        kind: Kind::Plug(Plug {
            id: "host_polyline",
            make: freehand,
            controls: &[Control::Size],
            makes: None,
            call: None,
        }),
        medium: None,
    },
    Entry {
        id: "arc",
        cmd: &table::ludwig::ARC,
        name: "Arc",
        kind: Kind::Plug(Plug {
            id: "host_arc",
            make: freehand,
            controls: &[Control::Size],
            makes: None,
            call: Some(Call::new(new_sheet, "{}")),
        }),
        medium: None,
    },
];

fn rig() -> Rig {
    Rig::with(Catalogue::with(&HOST))
}

fn args(text: &str) -> Value {
    json::parse(text).unwrap()
}

const THREE_FOUR: &str = r#"{"from": [0, 0], "to": [3000, 4000]}"#;

#[test]
fn a_dry_call_proposes_and_the_commit_makes_exactly_that() {
    let mut r = rig();
    let before = r.pad.book().to_json();
    let checks =
        vec![Check { item: 0, length: 5000.0 }, Check { item: 0, length: 4999.0 }, Check { item: 1, length: 1.0 }];
    let p = r.pad.call("line", &args(THREE_FOUR), checks).unwrap().clone();
    assert_eq!(r.pad.book().to_json(), before, "a dry call leaves the book as it is");
    let made: Vec<_> = p.made().map(|(id, body)| (id.clone(), body.clone())).collect();
    assert_eq!(made.len(), 1);
    let oks: Vec<_> = p.verdicts.iter().map(|v| (v.is, v.ok())).collect();
    assert_eq!(oks, [(Some(5000.0), true), (Some(5000.0), false), (None, false)], "an item not made has no measure");
    assert!(!p.ok());

    assert!(r.pad.commit_proposal(p.base, &p.id).is_err());
    let accepted = r.pad.call("line", &args(THREE_FOUR), vec![Check { item: 0, length: 5000.0 }]).unwrap().clone();
    assert_eq!(accepted.base, p.base);
    assert_ne!(accepted.id, p.id);
    assert!(r.pad.commit_proposal(p.base, &p.id).is_err());
    assert_eq!(r.pad.book().to_json(), before);
    r.pad.commit_proposal(accepted.base, &accepted.id).unwrap();
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let kept = sheet.item(accepted.made().next().unwrap().0).expect("the proposed id");
    assert_eq!(&kept.body, accepted.made().next().unwrap().1, "the proposed body, bit for bit");
    assert_eq!(r.pad.commit_proposal(p.base, &p.id), Err(PadError::Proposal(ProposalRefusal::Stale)));
    assert_eq!(r.pad.proposal(), None);
}

#[test]
fn a_change_to_the_book_makes_the_proposal_stale() {
    let mut r = rig();
    let p = r.pad.call("line", &args(THREE_FOUR), Vec::new()).unwrap().clone();
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(
        r.pad.proposal(),
        Some(&p),
        "an undo with nothing to undo leaves the book, and the proposal, as they were"
    );
    let n = r.items();
    r.drag((100.0, 100.0), (300.0, 160.0)); // the pencil, the session's first tool
    assert_eq!(r.items(), n + 1, "the hand drew a stroke");
    let n = n + 1;
    assert_eq!(r.pad.proposal(), None, "nothing left to commit");
    assert!(r.pad.commit_proposal(p.base, &p.id).is_err());
    assert_eq!(r.items(), n, "a stale commit changes nothing");

    // On the book as it is, the same call makes the same path under a new id.
    let again = r.pad.call("line", &args(THREE_FOUR), Vec::new()).unwrap().clone();
    assert!(again.base > p.base);
    r.pad.commit_proposal(again.base, &again.id).unwrap();
    assert_eq!(r.items(), n + 1);
    // Undo takes it back as one step.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.items(), n);
}

#[test]
fn a_call_that_makes_nothing_is_refused_by_name() {
    let mut r = rig();
    let err = |r: &mut Rig, id: &str, a: &str| r.pad.call(id, &args(a), Vec::new()).map(|_| ()).unwrap_err();
    assert_eq!(err(&mut r, "circle", THREE_FOUR), PadError::UnknownTool("circle".into()));
    let not_callable = PadError::Proposal(ProposalRefusal::NotCallable);
    assert_eq!(err(&mut r, "pencil", THREE_FOUR), not_callable);
    assert_eq!(err(&mut r, "polyline", THREE_FOUR), not_callable);
    assert_eq!(err(&mut r, "line", r#"{"from": [1, 1], "to": [1, 1]}"#), PadError::Call("no length".into()));
    assert_eq!(r.pad.proposal(), None);

    // A locked sheet takes no edit: the dry run finds it as the commit would.
    let sheet = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{sheet}","locked":true}}"#));
    assert!(matches!(err(&mut r, "line", THREE_FOUR), PadError::Edit(_)));
}

/// What a program sends and reads over the wire: the call and the commit as JSON, the proposal as JSON.
#[test]
fn the_call_and_its_proposal_go_as_json() {
    let config = Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue: Catalogue::with(&HOST) };
    let mut b = Bridge::new(config);
    let send = |b: &mut Bridge, text: &str, f: fn(&mut Bridge, usize) -> u32| {
        b.reserve(text.len())[..text.len()].copy_from_slice(text.as_bytes());
        let n = f(b, text.len());
        let out = String::from_utf8(b.buffer()[..(n & !REFUSED) as usize].to_vec()).unwrap();
        (n & REFUSED != 0, out)
    };
    let call = r#"{"id":"line","args":{"from":[0,0],"to":[3000,4000]},"checks":[{"item":0,"length":5000}]}"#;
    let (refused, text) = send(&mut b, call, Bridge::call);
    assert!(!refused, "{text}");
    let p = b.pad().proposal().expect("kept").clone();
    let id = &p.made().next().unwrap().0.0;
    let head = format!(
        r#"{{"base":{},"proposal":"{}","made":[{{"id":"{id}","body":{{"kind":"path","start":[0.0,0.0],"#,
        p.base, p.id
    );
    assert!(text.starts_with(&head), "{text}");
    let tail = r#""length":5000.0}],"checks":[{"item":0,"length":5000.0,"is":5000.0,"ok":true}],"ok":true}"#;
    assert!(text.ends_with(tail), "{text}");

    assert!(send(&mut b, r#"{"id":"line","args":{}}"#, Bridge::call).0, "no `from`: refused");
    assert_eq!(b.pad().proposal(), None, "a refused call leaves nothing to commit");
    send(&mut b, call, Bridge::call);
    let p = b.pad().proposal().unwrap().clone();
    let (base, id) = (p.base, p.id);
    assert!(send(&mut b, &format!(r#"{{"base":{base}}}"#), Bridge::commit).0);
    assert!(send(&mut b, &format!(r#"{{"base":{},"proposal":"{id}"}}"#, base + 1), Bridge::commit).0, "another base");
    let (refused, _) = send(&mut b, &format!(r#"{{"base":{base},"proposal":"{id}"}}"#), Bridge::commit);
    assert!(!refused);
    let sheet = b.pad().book().sheet(b.pad().active_sheet()).unwrap();
    assert_eq!(sheet.live().count(), 1);
}

/// A program beside the hand asks and is answered in JSON; only a commit gives the page something to refresh.
#[test]
fn a_program_beside_the_hand_is_answered() {
    let mut r = rig();
    let read = |r: &mut Rig, known: &str| {
        let (text, effects) = r.pad.answer(&format!(r#"{{"ask":"read","known":{known}}}"#));
        assert_eq!(effects, Effects::default());
        text
    };
    let whole = read(&mut r, "null");
    let (at, book) = whole.split_once(r#","book":"#).unwrap();
    assert_eq!(book.strip_suffix('}').unwrap(), r.pad.book().to_json());
    assert_eq!(read(&mut r, &format!("{at}}}")), format!("{at}}}"), "the book known is not sent again");

    let ask = |r: &mut Rig, rest: &str| r.pad.answer(&format!(r#"{{"at":{at}}},{rest}}}"#));
    let refused = |answer: (String, Effects), code: &str| {
        assert!(answer.0.starts_with(&format!(r#"{{"refused":{{"code":"{code}","message":"#)), "{}", answer.0);
        assert_eq!(answer.1, Effects::default());
    };
    refused(ask(&mut r, r#""ask":"propose","request":{"id":"arc"}"#), "out_of_scope");
    assert_eq!(r.pad.proposal(), None);
    refused(ask(&mut r, r#""ask":"propose","request":{"id":"polyline"}"#), "row_not_callable");
    refused(ask(&mut r, r#""ask":"dance""#), "bad_request");
    refused(r.pad.answer("not json"), "bad_request");

    let line = format!(r#""ask":"propose","request":{{"id":"line","args":{THREE_FOUR}}}"#);
    let (text, effects) = ask(&mut r, &line);
    assert_eq!(effects, Effects { scene: true, chrome: true, ..Effects::default() }, "the person sees it");
    let id = r.pad.proposal().unwrap().id.clone();
    assert!(text.starts_with(&format!(r#"{{"record":{{"base":0,"proposal":"{id}","#)), "{text}");
    assert!(text.ends_with(r#""summary":"line on sheet-1: makes 1 item (length 5000); no checks."}"#), "{text}");
    let receipt = format!(r#"{{"ask":"receipt","proposal":"{id}"}}"#);
    assert_eq!(r.pad.answer(&receipt).0, r#"{"revision":null}"#);
    let commit = format!(r#""ask":"commit","proposal":"{id}""#);
    let (text, effects) = ask(&mut r, &commit);
    assert_eq!(text, r#"{"revision":1}"#);
    assert!(effects.scene && effects.book);
    assert_eq!(r.items(), 1);
    refused(ask(&mut r, &commit), "stale");
    assert_eq!(r.pad.answer(&receipt).0, r#"{"revision":1}"#);
    refused(r.pad.answer(r#"{"ask":"commit","at":{"session":"x","revision":1,"sheet":"sheet-1"}}"#), "wrong_session");
}

/// Asks for a line as a program does, and gives back where it read the book and the proposal's id.
fn proposed(r: &mut Rig) -> (String, String) {
    let at = r.pad.answer(r#"{"ask":"read"}"#).0.split_once(r#","book":"#).unwrap().0.to_owned();
    let request = format!(r#"{{"id":"line","args":{THREE_FOUR}}}"#);
    let (text, effects) = r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"propose","request":{request}}}"#));
    assert!(text.starts_with(r#"{"record""#), "{text}");
    assert!(effects.scene && effects.chrome && !effects.book, "the person sees it, and the book is as it was");
    (at, r.pad.proposal().unwrap().id.clone())
}

fn commit(r: &mut Rig, (at, id): &(String, String)) -> (String, Effects) {
    r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"commit","proposal":"{id}","person":true}}"#))
}

fn reply(r: &mut Rig, id: &str, yes: bool, words: &str) -> Result<Effects, String> {
    r.pad.command(Command::Answer { proposal: id.into(), yes, words: words.into() }).map_err(|e| e.code().to_owned())
}

/// The marks sent to the painter, by their colours.
fn sent(r: &mut Rig) -> (Vec<u32>, usize) {
    let d = r.pad.take_scene();
    (d.upserts.iter().flat_map(|u| u.parts.iter().map(|p| p.colour.0)).collect(), d.removes.len())
}

/// N3.7d: what a program proposes is on the drawing in one accent colour until the person answers in the page.
#[test]
fn a_proposal_shows_until_the_person_answers_it() {
    let mut r = rig();
    r.pad.take_scene();
    let p = proposed(&mut r);
    let accent = 0xd614_a8ff;
    assert_eq!(sent(&mut r), (vec![accent], 0));
    let said = r.pad.chrome().agent;
    assert_eq!((said.len(), said[0].stand, said[0].ok), (1, Stand::Open, true));
    assert_eq!(said[0].summary, "Line on Sheet 1: makes 1 item (length 5000); no checks.");
    // The program asks to commit, and is told to wait as often as it asks.
    for _ in 0..2 {
        assert_eq!(commit(&mut r, &p), (r#"{"waiting":true}"#.to_owned(), Effects::default()));
    }
    assert_eq!(r.items(), 0);

    let done = reply(&mut r, &p.1, true, "").unwrap();
    assert!(done.book && done.scene && done.chrome);
    let (colours, removed) = sent(&mut r);
    assert!(removed == 1 && colours.len() == 1 && colours[0] != accent, "the line itself is there instead");
    assert_eq!((r.items(), r.pad.chrome().agent[0].stand), (1, Stand::Saved));
    assert_eq!(commit(&mut r, &p), (r#"{"revision":1}"#.to_owned(), Effects::default()), "it finds it done");
    assert_eq!(reply(&mut r, &p.1, true, ""), Err("gone".into()), "once");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.items(), 0, "one undo takes it back");
}

#[test]
fn a_no_goes_back_to_the_program_with_the_words() {
    let mut r = rig();
    let p = proposed(&mut r);
    r.pad.take_scene();
    let done = reply(&mut r, &p.1, false, "  a little shorter ").unwrap();
    assert!(done.scene && done.chrome && !done.book);
    assert_eq!((sent(&mut r).1, r.items()), (1, 0));
    let said =
        r#"{"refused":{"code":"declined","message":"the person declined this proposal and said: a little shorter"}}"#;
    assert_eq!(commit(&mut r, &p).0, said);
    assert_eq!(r.pad.chrome().agent[0].words, "a little shorter");
    // Another may follow, and the first keeps its line.
    let next = proposed(&mut r);
    assert_ne!(next.1, p.1);
    let stands: Vec<_> = r.pad.chrome().agent.iter().map(|s| s.stand).collect();
    assert_eq!(stands, [Stand::Declined, Stand::Open]);
}

#[test]
fn a_change_of_the_drawing_takes_a_proposal_away() {
    let mut r = rig();
    let p = proposed(&mut r);
    r.pad.take_scene();
    r.pad.command(Command::NewLayer { name: "Walls".into() }).unwrap();
    assert_eq!(sent(&mut r).1, 1);
    assert_eq!(r.pad.chrome().agent[0].stand, Stand::Gone);
    assert!(commit(&mut r, &p).0.starts_with(r#"{"refused":{"code":"stale""#));
    assert_eq!(reply(&mut r, &p.1, true, ""), Err("gone".into()));
    // A second proposal takes the place of one that still stands.
    let (a, b) = (proposed(&mut r), proposed(&mut r));
    assert_eq!(reply(&mut r, &a.1, true, ""), Err("gone".into()));
    let stands: Vec<_> = r.pad.chrome().agent.iter().map(|s| s.stand).collect();
    assert_eq!(stands, [Stand::Gone, Stand::Gone, Stand::Open]);
    assert_eq!(reply(&mut r, &b.1, true, "").map(|e| e.book), Ok(true));
}

/// A session remembers its last commits, not all of them.
#[test]
fn a_session_remembers_its_last_64_commits() {
    let mut r = rig();
    let ids: Vec<String> = (0..65)
        .map(|_| {
            let id = r.pad.call("line", &args(THREE_FOUR), vec![]).unwrap().id.clone();
            r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
            id
        })
        .collect();
    assert_eq!(r.pad.receipt(&ids[0]), None);
    assert_eq!((r.pad.receipt(&ids[1]), r.pad.receipt(&ids[64])), (Some(2), Some(65)));
}
