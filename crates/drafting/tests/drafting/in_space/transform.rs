use super::*;

#[test]
fn mirror_and_align_in_the_model_take_only_the_chosen_post() {
    let mut r = posts();
    let before = part(&r, "Post").def.clone();
    run(&mut r, "mirror");
    take(&mut r, 2);
    r.cmd(r#"{"do":"cycle"}"#);
    corner(&mut r, [7000.0, 0.0, 0.0]);
    sight(&mut r, [7000.0, 1000.0, 0.0], true, false);
    let view = r.pad.space().unwrap();
    assert!(view.copies && !view.edges.is_empty());
    corner(&mut r, [7000.0, 1000.0, 0.0]);
    let def = &part(&r, "Post").def;
    assert_eq!(def.places.len(), 5);
    assert!(def.places[4].pose.mirrored);
    assert_eq!(def.places[4].pose.axes().unwrap().0.x, 12000.0);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(part(&r, "Post").def, before);
    run(&mut r, "align");
    take(&mut r, 2);
    for [x, y] in [[0., 0.], [100., 200.], [100., 0.], [100., 300.]] {
        corner(&mut r, [x, y, 0.]);
    }
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 0], [100, 2200, 0], [3000, 0, 0]]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(part(&r, "Post").def, before);
}

#[test]
fn two_corners_choose_the_axis_and_a_typed_turn_agrees_with_a_call() {
    let mut r = posts();
    let before = part(&r, "Post").def.clone();
    run(&mut r, "rotate");
    take(&mut r, 1);
    r.cmd(r#"{"do":"cycle"}"#);
    corner(&mut r, [120., 100., 200.]);
    corner(&mut r, [120., 100., 200.]);
    assert!(notice(&mut r).contains("distinct"), "{}", notice(&mut r));
    corner(&mut r, [425., 315., 630.]);
    assert_eq!(r.pad.space().unwrap().picks.len(), 2);
    typed(&mut r, "37");
    let made = part(&r, "Post").def.clone();
    assert_ne!(made.places[1], before.places[1]);
    assert_eq!(made.places[0], before.places[0]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(part(&r, "Post").def, before);
    call(&mut r, "rotate", r#"{"parts":["Post"],"place":1,"axis_points":[[120,100,200],[425,315,630]],"degrees":37}"#);
    assert_eq!(part(&r, "Post").def, made);
}
