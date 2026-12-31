//! Every setting by its row (V259): typed, read, refused by name, and as it was at first.

use crate::rig::Rig;
use crate::rig::line::{ludwig, said};
use ludwig_book::json;
use ludwig_ops::modes::Mode;
use ludwig_ops::settings::{Kind, SETTINGS, find};

/// The rig opens the command line, which is a setting too.
fn rig() -> Rig {
    let mut r = ludwig(Mode::Design);
    r.pad.set_setting(find("command_line").unwrap(), None).unwrap();
    r
}

#[test]
fn a_setting_is_typed_by_its_name() {
    let mut r = rig();
    for (word, answer) in [
        ("set", "Every setting is as at first."),
        ("set double tap 800", "Double tap 800 ms"),
        ("set Double Tap 800 ms", "Double tap 800 ms"),
        ("set steady strokes 40", "Steady strokes 40%"),
        ("set keys rest never", "Keys rest never"),
        ("set latch_lift double tap", "A latched pen lifts with double tap"),
        ("set angle steps off", "Angle steps off"),
        ("set size of a step 30", "Size of a step 30°"),
        ("set size of a step 7", "Size of a step: 5, 10, 15, 30, 45, 90 °."),
        ("set double tap 9000", "Double tap: 250 to 1200 ms."),
        ("set steady strokes reset", "Steady strokes by medium"),
        ("set keys rest reset", "Keys rest 20 s"),
        ("set", "Angle steps off, Size of a step 30°, A latched pen lifts with double tap, Double tap 800 ms"),
    ] {
        assert_eq!(said(&mut r, word), answer, "{word}");
    }
}

/// Each row takes a value that is not the one at first, keeps it through a reload, and goes back.
#[test]
fn every_row_is_set_kept_and_put_back() {
    for s in SETTINGS {
        let mut r = rig();
        let first = r.pad.setting_said(s);
        let to = match s.kind {
            Kind::Switch if first.ends_with(" on") => "off".to_owned(),
            Kind::Switch => "on".to_owned(),
            Kind::Choice(all) => all.last().unwrap().1.to_owned(),
            Kind::Step(all, _) => all[0].to_string(),
            Kind::Number { high, .. } => high.to_string(),
        };
        let then = r.pad.set_setting(s, Some(&to)).unwrap();
        assert_ne!(then, first, "{}", s.id);
        assert_eq!(r.pad.settings_changed(), [s], "{}: nothing else moved", s.id);
        let kept = json::to_string(&r.pad.chrome().prefs);
        let mut again = rig();
        again.cmd(&format!(r#"{{"do":"prefs","prefs":{kept}}}"#));
        assert_eq!(again.pad.setting_said(s), then, "{} is kept", s.id);
        assert_eq!(r.pad.set_setting(s, None).unwrap(), first, "{}", s.id);
        assert!(r.pad.settings_changed().is_empty());
        assert!(r.pad.set_setting(s, Some("perhaps")).is_err(), "{}", s.id);
    }
}

/// A program reads every row and sets one; what the person alone decides it cannot, and the person reads what it did.
#[test]
fn an_agent_sets_all_but_its_own_limits() {
    let mut r = rig();
    let mut ask = |question: &str| r.pad.answer(question).0;
    let all = ask(r#"{"ask":"settings"}"#);
    assert!(SETTINGS.iter().all(|s| all.contains(&format!(r#""id":"{}""#, s.id))));
    let one = ask(r#"{"ask":"settings","id":"double_tap","to":"800"}"#);
    assert!(one.contains(r#""is":"800 ms""#) && one.contains(r#""changed":true"#), "{one}");
    for (question, why) in [
        (r#"{"ask":"settings","id":"ask","to":"never"}"#, "`ask` is the person's alone to set"),
        (r#"{"ask":"settings","id":"ask","reset":true}"#, "`ask` is the person's alone to set"),
        (r#"{"ask":"settings","id":"colour","to":"red"}"#, "no setting `colour`"),
        (r#"{"ask":"settings","id":"double_tap","to":"9000"}"#, "Double tap: 250 to 1200 ms."),
        (r#"{"ask":"settings","to":"800"}"#, "say the `id` of the setting"),
    ] {
        let said = ask(question);
        assert!(said.contains("refused") && said.contains(why), "{question}: {said}");
    }
    let back = ask(r#"{"ask":"settings","id":"double_tap","reset":true}"#);
    assert!(!back.contains("changed"), "{back}");
    let told: Vec<_> = r.pad.chrome().line.said.iter().map(|s| s.text.clone()).collect();
    assert_eq!(told, ["The assistant set: Double tap 800 ms", "The assistant set: Double tap 500 ms"]);
}
