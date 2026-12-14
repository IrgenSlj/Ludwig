mod rig;

use ludwig_sketchbook::Point2;
use rig::Rig;

#[test]
fn zoom_fit_uses_the_selection_or_home_and_horizontal_pan_leaves_the_zoom() {
    let mut r = Rig::new();
    let home = *r.pad.viewport();
    r.drag((520.0, 390.0), (600.0, 390.0));
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(550.0, 390.0);
    r.settle();
    assert_eq!(r.pad.chrome().status.selected, 1);
    let book = r.pad.book().to_json();
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    let fitted = *r.pad.viewport();
    let centre = fitted.to_screen(home.to_sheet(Point2::new(560.0, 390.0)));
    assert!(centre.distance(home.at) < 12.0, "selection centred within its ink bounds");
    assert!(fitted.px_per_unit > home.px_per_unit);
    r.cmd(r#"{"do":"pan_view","dx":30,"dy":0}"#);
    assert_eq!(r.pad.viewport().px_per_unit, fitted.px_per_unit);
    assert!((r.pad.viewport().to_screen(fitted.centre).x - fitted.at.x - 30.0).abs() < 1e-8);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    assert_eq!(*r.pad.viewport(), fitted);
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    assert_eq!(*r.pad.viewport(), home);
    assert_eq!(r.pad.book().to_json(), book);
}
