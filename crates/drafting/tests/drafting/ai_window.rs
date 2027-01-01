//! The AI window as the session keeps it (T5): open or closed, its tab, and what a program's proposal does to it.

use crate::grid_leads::{ask, call};
use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Mods, Phase};
use ludwig_sketchbook::pad::{Command, Did, Pace, Prefs, Stand, Tab};
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn window(r: &Rig) -> (bool, Option<Tab>, bool) {
    let ai = r.pad.chrome().ai;
    (ai.open, ai.tab, ai.waits)
}

/// The program reads the drawing, and works on this sheet.
fn works_on(r: &mut Rig, sheet: &str) {
    let said = r.pad.answer(&format!(r#"{{"ask":"read","known":null,"on":"{sheet}"}}"#)).0;
    assert!(!said.contains("refused"), "{said}");
}

/// The sheet that is open, and the one the program is on where the window stays away from it.
fn seen(r: &Rig) -> (String, Option<String>) {
    (r.pad.active_sheet().0.clone(), r.pad.chrome().ai.away.map(|on| on.0))
}

/// A program beside the hand proposes a line, as the page passes it on.
fn propose(r: &mut Rig) {
    let at = r.pad.answer(r#"{"ask":"read"}"#).0;
    let at = at.split_once(r#","book":"#).unwrap().0.to_owned();
    let request = r#"{"id":"line","args":{"refs":[[0,0],[30,40]]}}"#;
    let said = r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"propose","request":{request}}}"#)).0;
    assert!(said.contains(r#""ok":true"#), "{said}");
}

#[test]
fn it_starts_closed_with_no_ai_and_is_kept() {
    let mut r = rig();
    assert_eq!(window(&r), (false, None, false));
    r.cmd(r#"{"do":"ai","open":true}"#);
    assert_eq!(window(&r), (true, None, false), "opened, nothing is chosen yet");
    r.cmd(r#"{"do":"ai","tab":"mcp"}"#);
    let prefs = json::to_string(&r.pad.chrome().prefs);
    let mut next = rig();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert_eq!(window(&next), (true, Some(Tab::Mcp), false));
    let old: Prefs = json::from_str("{}").unwrap();
    assert_eq!((old.ai.open, old.ai.tab), (false, None), "a record from before it reads as none");
}

#[test]
fn a_proposal_opens_it_until_the_person_shuts_it() {
    let mut r = rig();
    let drawn = r.sheet().live().count();
    propose(&mut r);
    assert_eq!(window(&r), (true, Some(Tab::Mcp), true), "where the proposals are");
    r.cmd(r#"{"do":"ai","open":false}"#);
    assert_eq!(window(&r), (false, Some(Tab::Mcp), true), "shut, its key says that one waits");
    propose(&mut r);
    assert_eq!(window(&r), (false, Some(Tab::Mcp), true), "it stays as the person left it");
    r.cmd(r#"{"do":"ai","open":true}"#);
    r.cmd(r#"{"do":"ai","tab":"none"}"#);
    assert_eq!(window(&r), (true, Some(Tab::None), false));
    assert_eq!(r.pad.chrome().agent.last().unwrap().stand, Stand::Declined, "with No AI what waited is turned down");
    assert_eq!(r.sheet().live().count(), drawn);
}

#[test]
fn a_model_on_this_computer_proposes_in_its_own_tab() {
    let mut r = rig();
    r.cmd(r#"{"do":"ai","open":true,"tab":"local","model":"small:4b"}"#);
    propose(&mut r);
    assert_eq!(window(&r), (true, Some(Tab::Local), true));
    r.cmd(r#"{"do":"ai","open":true,"tab":"local"}"#);
    assert_eq!(window(&r), (true, Some(Tab::Local), true), "the same tab again turns nothing down");
    assert_eq!(r.pad.chrome().prefs.ai.model.as_deref(), Some("small:4b"), "and the model stays");
    r.cmd(r#"{"do":"ai","tab":"mcp"}"#);
    assert_eq!(window(&r), (true, Some(Tab::Mcp), false), "another tab does");
}

/// What a program draws leaves the window as the person has it, also where their hand was on nothing yet: not another sheet, not 3D (V463).
#[test]
fn the_window_stays_while_a_program_draws() {
    let mut r = rig();
    let first = r.pad.active_sheet().0.clone();
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    let plan = r.pad.active_sheet().0.clone();
    let book = json::to_string(r.pad.book());
    r = rig();
    r.pad.command(Command::Load { book }).unwrap();
    let on = r.pad.active_sheet().0.clone();
    let other = if on == first { plan } else { first };
    works_on(&mut r, &other);
    assert_eq!(seen(&r), (on.clone(), Some(other.clone())), "it says where the program is");
    propose(&mut r);
    assert_eq!((seen(&r).0, r.pad.chrome().in_space), (on, false));
}

/// One key has the window go where the program works, so that the person sees it draw, until their own hand is on the drawing.
#[test]
fn the_window_goes_where_the_program_works_until_the_hand_takes_over() {
    let mut r = rig();
    let first = r.pad.active_sheet().0.clone();
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    let plan = r.pad.active_sheet().0.clone();
    let at = |sheet: &String, away: Option<&String>| (sheet.clone(), away.cloned());

    // The hand made the figure, so the window stays there and says where the program is.
    works_on(&mut r, &first);
    assert_eq!(seen(&r), at(&plan, Some(&first)));
    r.cmd(r#"{"do":"ai","follow":true}"#);
    assert_eq!(seen(&r), at(&first, None), "one key goes there");
    works_on(&mut r, &plan);
    assert_eq!(seen(&r), at(&plan, None), "and from then on the window goes along");
    works_on(&mut r, &first);
    assert_eq!(seen(&r), at(&first, None));

    let middle = Point2::new(400.0, 300.0);
    let hands: [&dyn Fn(&mut Rig); 5] = [
        &|r| _ = r.ev(Phase::Down, middle),
        &|r| _ = r.pad.wheel(middle, Point2::new(0.0, 40.0), Mods::default(), r.t),
        &|r| r.cmd(r#"{"do":"zoom","k":2}"#),
        &|r| r.cmd(r#"{"do":"pick","tool":"line"}"#),
        &|r| r.cmd(&format!(r#"{{"do":"select","sheet":"{first}"}}"#)),
    ];
    for (n, hand) in hands.into_iter().enumerate() {
        r.cmd(r#"{"do":"ai","follow":true}"#);
        works_on(&mut r, &first);
        assert_eq!(seen(&r), at(&first, None), "hand {n}");
        hand(&mut r);
        works_on(&mut r, &plan);
        assert_eq!(seen(&r), at(&first, Some(&plan)), "hand {n}: it stays");
        r.ev(Phase::Up, middle);
    }
    // They go there themselves: nothing more to tell.
    r.cmd(&format!(r#"{{"do":"select","sheet":"{plan}"}}"#));
    assert_eq!(seen(&r), at(&plan, None));

    // With No AI nobody is anywhere.
    works_on(&mut r, &first);
    assert_eq!(seen(&r), at(&plan, Some(&first)));
    r.cmd(r#"{"do":"ai","tab":"none"}"#);
    assert_eq!(seen(&r), at(&plan, None));
}

/// The program sets what the window shows, and waits for no hand but one that is in the middle of something, which would be lost.
#[test]
fn the_program_sets_the_views_but_in_the_middle_of_a_line() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    let first = r.pad.active_sheet().0.clone();
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    let plan = r.pad.active_sheet().0.clone();
    let look = |r: &mut Rig, sheet: &str, space: &str| {
        r.pad.answer(&format!(r#"{{"ask":"look","sheet":"{sheet}","space":{space}}}"#)).0
    };
    let stands = |r: &Rig| {
        let c = r.pad.chrome();
        (r.pad.active_sheet().0.clone(), c.in_space, c.ai.views)
    };
    // A line is begun: the window stays, and says that other views wait, until it is done.
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.tap(Point2::new(100.0, 100.0));
    assert_eq!(look(&mut r, &first, "true"), r#"{"waiting":true}"#);
    assert_eq!(stands(&r), (plan.clone(), false, true));
    r.tap(Point2::new(200.0, 100.0));
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(stands(&r), (plan.clone(), false, false), "the page asks again");
    // Or until the person asks to see them.
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.tap(Point2::new(100.0, 200.0));
    assert!(stands(&r).2);
    r.cmd(r#"{"do":"ai","follow":true}"#);
    assert!(!stands(&r).2);
    assert_eq!(look(&mut r, &first, "true"), r#"{"set":true}"#);
    assert_eq!(stands(&r), (first.clone(), true, false));
    assert_eq!(look(&mut r, &plan, "false"), r#"{"set":true}"#, "setting them was no hand");
    r.in_3d();
    r.in_2d();
    assert_eq!(look(&mut r, &plan, "false"), r#"{"set":true}"#, "nor is looking at it in 3D by the switch");
    assert!(look(&mut r, "sheet-none", "false").contains("no_sheet"));
    assert!(look(&mut r, &first, "7").contains("bad_request"));
    assert_eq!(stands(&r), (plan.clone(), false, false), "a refused one changes nothing");

    // The program is where it has the window look: nothing says that it is elsewhere, on the sheet it read before.
    works_on(&mut r, &first);
    assert_eq!(look(&mut r, &plan, "false"), r#"{"set":true}"#);
    assert_eq!(r.pad.chrome().ai.away, None, "it is on the sheet it shows");

    // The program cannot make a sheet the person's own by showing it: a change there still waits for their yes.
    assert_eq!(look(&mut r, &first, "false"), r#"{"set":true}"#);
    propose(&mut r);
    assert!(r.pad.chrome().agent.last().unwrap().asks);
}

/// A program proposes this on `sheet`, and asks at once to have it saved; `person` where its host has the person say yes to each.
fn step(r: &mut Rig, sheet: &str, request: &str, person: bool) -> String {
    both(r, sheet, request, person).1
}

/// The same, with what the proposal was answered before.
fn both(r: &mut Rig, sheet: &str, request: &str, person: bool) -> (String, String) {
    let at = r.pad.answer(&format!(r#"{{"ask":"read","on":"{sheet}","person":{person}}}"#)).0;
    // It names the sheet that is open; the program names the one it works on.
    let at = format!(r#"{},"sheet":"{sheet}""#, at.split_once(r#","sheet":"#).unwrap().0);
    let said = r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"propose","request":{request}}}"#)).0;
    assert!(said.contains(r#""ok":true"#), "{said}");
    let id = r.pad.proposal().unwrap().id.clone();
    (said, r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"commit","proposal":"{id}","person":{person}}}"#)).0)
}

const LINE: &str = r#"{"id":"line","args":{"refs":[[0,0],[30,40]]}}"#;
const WAITS: &str = r#"{"waiting":true}"#;

fn delete(r: &Rig) -> String {
    let item = r.sheet().live().next().unwrap().meta.id.clone();
    format!(r#"{{"id":"delete","args":{{"items":["{item}"]}}}}"#)
}

/// The person's key says when a program's step waits for their yes (V204), over what its host was told.
#[test]
fn the_key_says_which_steps_wait_for_a_yes() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    let other = r.pad.active_sheet().0.clone();
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    let open = r.pad.active_sheet().0.clone();
    let figure = r#"{"id":"new_figure","args":{"name":"Frame"}}"#;
    let mut waits = |ask: &str, person: bool| {
        r.cmd(&format!(r#"{{"do":"ai","ask":"{ask}"}}"#));
        let made =
            [(&open, LINE), (&other, LINE), (&open, figure)].map(|(on, what)| step(&mut r, on, what, person) == WAITS);
        let gone = delete(&r);
        (made, step(&mut r, &open, &gone, person) == WAITS)
    };
    // Something to delete is there in each round: the first key that lets a line through comes first.
    for person in [true, false] {
        assert_eq!(waits("never", person), ([false; 3], false), "Undo brings back all of it");
        assert_eq!(waits("matters", person), ([false, true, true], true), "another sheet, a new figure, a deletion");
        assert_eq!(waits("each", person), ([true; 3], true));
    }
}

#[test]
fn without_a_key_the_host_decides_and_the_window_shows_it() {
    use ludwig_sketchbook::pad::Ask;
    let mut r = rig();
    let on = r.pad.active_sheet().0.clone();
    assert_eq!(r.pad.chrome().ai.ask, Ask::Each, "nobody has said so yet");
    assert_ne!(step(&mut r, &on, LINE, false), WAITS);
    assert_eq!(r.pad.chrome().ai.ask, Ask::Matters);
    assert_eq!(step(&mut r, &on, LINE, true), WAITS);
    assert_eq!(r.pad.chrome().ai.ask, Ask::Each);
    assert_eq!(r.pad.chrome().prefs.ai.ask, None, "what a host says is not kept as the person's");
}

#[test]
fn never_ask_is_kept_and_nothing_opens_or_waits() {
    use ludwig_sketchbook::pad::Ask;
    let mut r = rig();
    let on = r.pad.active_sheet().0.clone();
    // What waited goes through once its program asks again.
    assert_eq!(step(&mut r, &on, LINE, true), WAITS);
    assert!(r.pad.chrome().ai.waits);
    r.cmd(r#"{"do":"ai","open":false,"ask":"never"}"#);
    assert!(!r.pad.chrome().ai.waits, "it waits for nobody now");

    let prefs = json::to_string(&r.pad.chrome().prefs);
    let mut next = rig();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert_eq!(next.pad.chrome().ai.ask, Ask::Never, "kept on this computer");
    assert!(!next.pad.book().to_json().contains("never"), "and never in the file");
    propose(&mut next);
    assert_eq!(window(&next), (false, Some(Tab::Mcp), false), "a step that asks nothing does not open the window");
    let on = next.pad.active_sheet().0.clone();
    assert_ne!(step(&mut next, &on, LINE, true), WAITS);
    let gone = delete(&next);
    assert_ne!(step(&mut next, &on, &gone, true), WAITS);
    assert_eq!(window(&next), (false, Some(Tab::Mcp), false), "nor does a deletion (V489)");
    assert!(json::from_str::<Prefs>(r#"{"ai":{"ask":"often"}}"#).is_err());
}

/// The book as a person reads it: without how often and when each thing was changed, which only rises.
fn things(r: &Rig) -> String {
    let counted = [r#""version":"#, r#""nonce":"#, r#""at_ms":"#];
    counted.iter().fold(r.pad.book().to_json(), |book, key| {
        let mut parts = book.split(key);
        let first = parts.next().unwrap_or_default().to_owned();
        parts.fold(first, |all, part| all + part.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.'))
    })
}

/// On "Never ask" a program deletes without a question what one Undo brings back (3.12, V489): each kind of thing there is, a layer
/// with what lies on it too. Where the person's key has it wait, the answer to `propose` said so before.
#[test]
fn on_never_ask_a_deletion_is_drawn_at_once_and_one_undo_brings_it_back() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (row, args) in [
        ("extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Post","origins":[[0,0,0],[3000,0,0]]}"#),
        ("line", r#"{"refs":[[5000,0],[6000,0]]}"#),
        ("level", r#"{"name":"Upper","level":2800}"#),
        ("grid", r#"{"steps_across":"2x6000","steps_up":"5000"}"#),
        ("material", r##"{"material":"Larch","made_as":"LW-TIMBER","colour":"#c89b6a"}"##),
        ("layer", r#"{"layer":"Empty"}"#),
        ("layer", r#"{"layer":"Openings","items":["opening"]}"#),
        ("line_type", r#"{"name":"Fence","dash":"dashed 6 3"}"#),
        ("print_look", r#"{"look":"Fire plan"}"#),
        (
            "view",
            r#"{"kept":"Street","stand":{"middle":[3000,2000,1600],"turn":240,"tilt":0,"height":9000,"perspective":true}}"#,
        ),
    ] {
        ask(&mut r, row, args).unwrap_or_else(|why| panic!("{row}: {why}"));
    }
    let on = r.pad.active_sheet().0.clone();
    let line = r.drawn().last().unwrap().meta.id.clone();
    let post = r.pad.book().parts.last().unwrap().meta.id.clone();
    for (row, args) in [
        ("delete", format!(r#"{{"items":["{line}"]}}"#)),
        ("delete_solid", format!(r#"{{"part":"{post}","place":1}}"#)),
        ("delete_solid", format!(r#"{{"part":"{post}"}}"#)),
        ("level", r#"{"name":"Upper","remove":true}"#.into()),
        ("grid", r#"{"remove":true}"#.into()),
        ("material", r#"{"material":"Larch","remove":true}"#.into()),
        ("layer", r#"{"layer":"Empty","remove":true}"#.into()),
        ("layer", r#"{"layer":"Openings","remove":true}"#.into()),
        ("line_type", r#"{"name":"Fence","remove":true}"#.into()),
        ("print_look", r#"{"look":"Fire plan","remove":true}"#.into()),
        ("view", r#"{"kept":"Street","remove":true}"#.into()),
        ("sheet", r#"{"remove":true}"#.into()),
    ] {
        let request = format!(r#"{{"id":"{row}","args":{args}}}"#);
        let before = things(&r);
        r.cmd(r#"{"do":"ai","open":false,"ask":"matters"}"#);
        let (said, done) = both(&mut r, &on, &request, true);
        assert!(said.contains(r#""waits":true"#) && done == WAITS, "{request}: {said} {done}");
        assert_eq!(things(&r), before, "{request}: nothing is gone yet");

        r.cmd(r#"{"do":"ai","open":false,"ask":"never"}"#);
        let (said, done) = both(&mut r, &on, &request, true);
        assert!(!said.contains(r#""waits""#) && done.contains("revision"), "{request}: {said} {done}");
        assert_eq!((r.pad.chrome().ai.open, r.pad.chrome().ai.waits), (false, false), "{request}: nothing opens");
        assert_ne!(things(&r), before, "{request}");
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(things(&r), before, "{request}: one Undo");
    }
}

/// With "Ask when it matters", what is wide waits for a yes on the person's own sheet too (V256): more than one storey, or
/// more than twenty things.
#[test]
fn a_change_of_two_storeys_or_of_many_things_waits_for_a_yes() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let on = r.pad.active_sheet().0.clone();
    call(&mut r, "level", r#"{"name":"Ground","level":0}"#);
    call(&mut r, "level", r#"{"name":"First","level":2800}"#);
    let columns = |origins: &str| {
        format!(
            r#"{{"id":"extrude","args":{{"outline":"outline","depth":90,"holes":[],"name":"Column","origins":[{origins}]}}}}"#
        )
    };
    let row = |n: usize| (0..n).map(|i| format!("[{},0,0]", 3000 * i)).collect::<Vec<_>>().join(",");
    let mut waits = |ask: &str, origins: &str| {
        r.cmd(&format!(r#"{{"do":"ai","ask":"{ask}"}}"#));
        step(&mut r, &on, &columns(origins), false) == WAITS
    };
    assert!(!waits("matters", "[0,0,0],[3000,0,0]"), "one storey");
    assert!(waits("matters", "[0,0,0],[0,0,2800]"), "two");
    assert!(!waits("never", "[0,0,0],[0,0,2800]"));
    assert!(!waits("matters", &row(20)));
    assert!(waits("matters", &row(21)), "many");
}

/// The line that says what goes on, and the pace the person chose (V510).
#[test]
fn a_program_gives_signs_and_hears_the_pace_that_is_kept() {
    let mut r = rig();
    let did = |r: &Rig| r.pad.chrome().ai.program.and_then(|p| p.did);
    let asks = |r: &mut Rig, ask: &str| r.pad.answer(&format!(r#"{{"ask":"{ask}","program":{{"name":"Helper"}}}}"#)).0;
    assert!(!asks(&mut r, "read").contains("pace"), "fast is what it is anyway");
    assert_eq!(did(&r), Some((Did::Looked, 1)));
    r.cmd(r#"{"do":"ai","pace":"together"}"#);
    assert!(asks(&mut r, "read").contains(r#""pace":"together""#));
    asks(&mut r, "talk");
    assert_eq!(did(&r), Some((Did::Looked, 2)), "to ask for a word is no sign");
    let open = r.pad.active_sheet().0.clone();
    assert!(step(&mut r, &open, LINE, false).contains("revision"));
    asks(&mut r, "read");
    assert_eq!(did(&r), Some((Did::Proposed, 4)), "what came of its step is read back with it");
    asks(&mut r, "read");
    assert_eq!(did(&r), Some((Did::Looked, 5)));
    let kept = json::to_string(&r.pad.chrome().prefs);
    let prefs: Prefs = json::from_str(&kept).unwrap();
    assert_eq!(prefs.ai.pace, Pace::Together, "{kept}");
}

/// Together the program's next step is held back while the person is in the middle of something; the window says so once.
#[test]
fn a_program_that_works_together_waits_for_the_hand() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    let hand = |r: &mut Rig| r.pad.answer(r#"{"ask":"hand","program":{"name":"Helper"}}"#).0 == WAITS;
    let held = |r: &Rig| r.pad.chrome().ai.program.unwrap().did == Some((Did::Held, 1));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.tap(Point2::new(100.0, 100.0));
    assert!(!hand(&mut r), "fast, it goes on");
    r.cmd(r#"{"do":"ai","pace":"together"}"#);
    assert!(hand(&mut r) && hand(&mut r) && held(&r), "a line is begun");
    r.tap(Point2::new(200.0, 100.0));
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(!hand(&mut r), "and done");

    // What is dragged counts too; what is selected does not.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.tap(Point2::new(150.0, 100.0));
    assert!(!r.pad.chrome().ai.program.unwrap().waits && !hand(&mut r));
    r.ev(Phase::Down, Point2::new(150.0, 100.0));
    assert!(hand(&mut r));
    r.ev(Phase::Up, Point2::new(150.0, 100.0));
    assert!(!hand(&mut r));

    // The switch is for those that connect: a model in the page's own tab is not asked to wait.
    r.ev(Phase::Down, Point2::new(150.0, 100.0));
    r.cmd(r#"{"do":"ai","tab":"local"}"#);
    assert!(!hand(&mut r));
}
