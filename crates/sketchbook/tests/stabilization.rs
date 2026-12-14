mod rig;

use ludwig_sketchbook::json;
use ludwig_sketchbook::model::Body;
use ludwig_sketchbook::pad::Command;
use rig::Rig;

#[test]
fn the_next_stroke_keeps_its_response_and_raw_samples_on_reopen() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"run","id":"free"}"#);
    for percent in [0, 100] {
        r.cmd(&format!(r#"{{"do":"stabilization","percent":{percent}}}"#));
        r.down(420.0, 190.0);
        for i in 1..=16 {
            r.mv(420.0 + f64::from(i) * 8.0, 190.0 + if i % 2 == 0 { -1.0 } else { 1.0 });
        }
        r.up(548.0, 189.0);
    }
    let book = r.pad.book().to_json();
    let mut reopened = Rig::new();
    reopened.pad.command(Command::Load { book }).unwrap();
    let sheet = reopened.pad.book().sheet(reopened.pad.active_sheet()).unwrap();
    let strokes: Vec<_> = sheet
        .live()
        .map(|item| match &item.body {
            Body::Stroke(s) => s,
            _ => panic!("a stroke"),
        })
        .collect();
    assert_eq!(strokes.len(), 2);
    assert_eq!(strokes[0].stabilization, Some(0));
    assert_eq!(strokes[1].stabilization, Some(100));
    assert_eq!(strokes[0].samples, strokes[1].samples);
    let change = json::from_str(r#"{"do":"stabilization","percent":101}"#).unwrap();
    assert!(r.pad.command(change).is_err());
    assert_eq!(r.pad.chrome().prefs.stabilization, Some(100));
}

#[test]
fn a_ruler_edge_overrides_freehand_stabilization() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"run","id":"free"}"#);
    r.cmd(r#"{"do":"stabilization","percent":100}"#);
    r.cmd(r#"{"do":"run","id":"rule"}"#);
    r.drag((380.0, 232.0), (520.0, 214.0));
    let item = r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().next().unwrap();
    let Body::Stroke(stroke) = &item.body else { panic!("a stroke") };
    assert!(stroke.edge_ink.is_some());
    assert_eq!(stroke.stabilization, None);
}
