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
