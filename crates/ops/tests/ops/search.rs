//! A command is found by everyday words, by a person and by an agent alike.

use ludwig_ops::table;

fn search(asked: &str, most: usize) -> Vec<&'static str> {
    table::search(asked, &table::all().collect::<Vec<_>>(), most).iter().map(|c| c.id).collect()
}

#[test]
fn everyday_words_find_the_command() {
    for (asked, id) in [
        ("round the corner", "fillet"),
        ("a hole for a window in a wall", "subtract"),
        ("schedule of doors", "part_list"),
        ("front view of the house", "elevation"),
        ("repeat in a grid", "array"),
        ("parallel line", "offset"),
        ("spline", "smooth_curve"),
        ("make it bigger", "scale"),
        ("flip", "mirror"),
        ("a file from another cad program", "import_dxf"),
        ("make a wall with a height", "extrude"),
        ("columns", "array"),
        ("which paper size", "edit_paper"),
        ("fill with brick", "hatch"),
        ("explode a block", "take_apart"),
        ("length of a line with its number", "dimension"),
        ("how big is this room", "area"),
        ("FILLET", "fillet"),
        ("Floor plan", "floor_plan"),
    ] {
        let found = search(asked, 5);
        assert!(found.contains(&id), "{asked}: {found:?}");
    }
    assert_eq!(search("fillet", 5)[0], "fillet");
}

#[test]
fn what_no_row_has_finds_nothing_and_the_most_is_kept() {
    assert!(search("xyzzy", 5).is_empty());
    assert!(search("", 5).is_empty());
    assert!(search("a", 5).is_empty());
    assert!(search("é", 5).is_empty());
    assert_eq!(search("wall", 2).len(), 2);
}

/// Who says a command's whole name means it, whatever else is in the sentence. What models asked on the bench (OC11e).
#[test]
fn a_command_that_is_named_comes_before_one_that_shares_a_word() {
    for (asked, id) in [
        ("move a beam", "move"),
        ("copy a solid part to another place", "copy"),
        ("draw a straight horizontal line of a given length", "line"),
        ("delete windows", "delete"),
        ("move an edge of the wall", "move_edge"),
        ("turn: rotate items about a point", "rotate"),
        ("bring it to the front", "to_front"),
    ] {
        assert_eq!(search(asked, 2)[0], id, "{asked}: {:?}", search(asked, 4));
    }
    assert_ne!(search("front view of the house", 1)[0], "to_front", "half a name is no name");
    for (asked, id) in [
        ("copy an item by an offset distance", "copy"),
        ("place a copy of an existing item at a point", "copy"),
        ("delete or remove an item from the sheet", "delete"),
        ("add a beam between two posts, copy a solid", "copy"),
    ] {
        assert!(search(asked, 2).contains(&id), "{asked}: {:?}", search(asked, 4));
    }
}

#[test]
fn a_slip_of_the_keys_finds_the_command_before_words_that_are_like_it() {
    let rows: Vec<_> = table::all().collect();
    let near = |id: &str| table::nearest(id, &rows, 6).iter().map(|c| c.id).collect::<Vec<_>>();
    for (wrong, right) in [("extrud", "extrude"), ("chamfre", "chamfer"), ("ofset", "offset"), ("poliline", "polyline")]
    {
        assert_eq!(near(wrong)[0], right, "{wrong}");
    }
    assert!(near("xyzzy").is_empty());
    let all = near("line");
    assert!(all.len() == 6 && (1..6).all(|i| !all[..i].contains(&all[i])), "{all:?}");
}

#[test]
fn the_solid_rail_answers_to_everyday_words() {
    let groups = ludwig_ops::modes::Mode::Solid.profile().groups;
    let rows: Vec<_> = groups.iter().flat_map(|g| g.rows.iter().copied()).collect();
    for (word, id) in [
        ("pull", "extrude"),
        ("lathe", "revolve"),
        ("along a path", "sweep"),
        ("steps", "stair"),
        ("slice", "split"),
        ("tie together", "group"),
        ("release", "ungroup"),
        ("insert", "place_block"),
        ("create block", "make_block"),
        ("explode", "take_apart"),
        ("rebuild", "restore"),
        ("parameter", "named_value"),
    ] {
        let found = table::search(word, &rows, 1);
        assert_eq!(found.first().map(|r| r.id), Some(id), "{word}");
    }
}
