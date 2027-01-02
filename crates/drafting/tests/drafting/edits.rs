//! Every kind of edit the book knows can be made by hand and by a program, or says here why not. A new kind fails
//! until it has its line.

use ludwig_drafting::{ARGUMENTS, ENTRIES};
use ludwig_ops::table;
use ludwig_sketchbook::pad::hosted;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use std::collections::BTreeSet;

const SOURCE: &str = include_str!("../../../book/src/edit/mod.rs");

/// Where the hand makes it.
enum Hand {
    /// This command.
    Run(&'static str),
    /// These words of a file of the page.
    Drawings(&'static str),
    Folders(&'static str),
    Sheet(&'static str),
    Hung(&'static str),
    Layers(&'static str),
    Family(&'static str),
    Views(&'static str),
    Scenes(&'static str),
    Materials(&'static str),
    LineTypes(&'static str),
    Recipes(&'static str),
    /// Nowhere yet; the row of the plan that brings it.
    Not(&'static str),
}
use Hand::{Drawings, Family, Folders, Hung, Layers, LineTypes, Materials, Not, Recipes, Run, Scenes, Sheet, Views};

macro_rules! page {
    ($file:literal) => {
        include_str!(concat!("../../../../apps/pad/", $file))
    };
}

/// The edit; how the hand makes it; the row that makes it by call, or why none.
const WAYS: &[(&str, Hand, &str)] = &[
    ("AddSheet", Drawings("do: 'new_sheet'"), "new_figure"),
    ("AddView", Run("section"), "section"),
    ("StandView", Views("windows.showStanding(at, sh)"), "view"),
    ("SetShows", Views("'beyond'"), "section"),
    ("RenameSheet", Drawings("do: 'rename_sheet'"), "title_block"),
    ("FileSheet", Folders("do: 'together'"), "sheet"),
    ("SetHome", Run("set_home"), "none: it is how a person's screen stands, and a program has no screen"),
    ("DeleteSheet", Sheet("do: 'delete_sheet'"), "sheet"),
    ("KeepOutlines", Sheet("do: 'delete_sheet'"), "sheet"),
    ("PlaceSheet", Run("move_drawing"), "move_drawing"),
    ("SheetState", Drawings("do: 'sheet_state'"), "sheet"),
    ("MoveSheet", Drawings("do: 'move_sheet'"), "sheet"),
    ("TurnSheet", Sheet("do: 'look'"), "none: paper and trace are the pad's, which no program draws in"),
    ("Below", Drawings("do: 'sheet_state'"), "none: how a person looks at a drawing under a sketch"),
    ("Sun", Sheet("do: 'sheet_state'"), "none: how a person looks at the paint of a sketch"),
    ("Hang", Hung("do: 'hang'"), "none: a file comes from the person's computer, and a program works in the drawing"),
    ("StyleSheet", Run("edit_paper"), "edit_paper"),
    ("ScaleSheet", Run("edit_paper"), "edit_paper"),
    ("TitleSheet", Sheet("do: 'title'"), "title_block"),
    ("SetFamily", Run("named_value"), "named_value"),
    ("FitView", Family("id: 'copy_type'"), "copy_type"),
    ("Add", Run("line"), "line"),
    ("Delete", Run("delete"), "delete"),
    ("Place", Run("move"), "move"),
    ("TurnOver", Run("mirror"), "mirror"),
    ("Reshape", Run("stretch"), "stretch"),
    ("RebuildPath", Run("trim"), "trim"),
    ("Restyle", Run("match"), "restyle"),
    ("Raise", Run("to_front"), "to_front"),
    ("Lower", Run("to_back"), "to_back"),
    ("Refill", Run("match"), "match"),
    ("Recut", Run("scissors"), "scissors"),
    ("Above", Run("cut_paper"), "cut_paper"),
    ("Retext", Run("text"), "text"),
    ("AddType", Run("types"), "types"),
    ("SetType", Run("types"), "types"),
    ("AddPart", Run("extrude"), "extrude"),
    ("SetPart", Run("union"), "union"),
    ("DeletePart", Run("delete_solid"), "delete_solid"),
    ("AddLayer", Layers("do: 'new_layer'"), "layer"),
    ("SetLayer", Layers("do: 'set_layer'"), "layer"),
    ("DeleteLayer", Layers("do: 'delete_layer'"), "layer"),
    ("AddPrint", Sheet("id: 'print_look'"), "print_look"),
    ("SetPrint", Sheet("set({ rest: value })"), "print_look"),
    ("DeletePrint", Sheet("set({ look, remove: true })"), "print_look"),
    ("AddEye", Scenes("stand: solids.stands()"), "view"),
    ("SetEye", Scenes("row({ kept: name, name: to })"), "view"),
    ("DeleteEye", Scenes("row({ kept: name, remove: true })"), "view"),
    ("MoveEye", Scenes("row({ kept: name, nth })"), "view"),
    ("AddMaterial", Materials("this.row('material', { material: name })"), "material"),
    ("SetMaterial", Materials("set({ colour: e.target.value })"), "material"),
    ("DeleteMaterial", Materials("set({ remove: true })"), "material"),
    ("AddLevel", Not("X14: with the floors that levels name"), "level"),
    ("SetLevel", Not("X14: with the floors that levels name"), "level"),
    ("DeleteLevel", Not("X14: with the floors that levels name"), "level"),
    ("AddLineType", LineTypes("this.row({ name, dash })"), "line_type"),
    ("SetLineType", LineTypes("rename: name })"), "line_type"),
    ("DeleteLineType", LineTypes("remove: true })"), "line_type"),
    ("AddGrid", Not("A3: by hand in the grid's third step"), "grid"),
    ("SetGrid", Not("A3: by hand in the grid's third step"), "grid"),
    ("DeleteGrid", Not("A3: by hand in the grid's third step"), "grid"),
    ("AddRecipe", Run("keep_recipe"), "keep_recipe"),
    ("SetRecipe", Recipes("{ rename: to }"), "keep_recipe"),
    ("DeleteRecipe", Recipes("{ remove: true }"), "keep_recipe"),
    ("AddUse", Run("recipe"), "recipe"),
    ("SetUse", Not("3.16: its values, in the window of the recipe"), "recipe"),
    ("DeleteUse", Recipes("{ remove: true }"), "keep_recipe"),
    ("PrintIn", Sheet("set({ look: name || null })"), "print_look"),
    ("LegendSheet", Sheet("set({ legend })"), "print_look"),
    ("ListParts", Run("part_list"), "part_list"),
    ("Lay", Layers("do: 'pick_layer'"), "layer"),
    ("Tie", Run("group"), "group"),
    ("Lift", Run("move"), "move"),
    ("HideLayers", Layers("do: 'leave_out'"), "layer"),
    ("SetAside", Run("layer_alone"), "layer"),
    ("MarkSolids", Run("hide"), "hidden"),
    ("MarkItem", Run("hide"), "hidden"),
    ("MarkPart", Run("hide"), "hidden"),
    ("LeaveOut", Layers("do: 'leave_out'"), "layer"),
    ("ShowWithin", Run("place_view"), "place_view"),
    ("TitleView", Layers("titled: !titled"), "place_view"),
    ("Resize", Run("scale"), "scale"),
];

/// The names of the kinds, read from where they are declared.
fn kinds() -> Vec<&'static str> {
    let body = SOURCE.split("pub enum Edit {\n").nth(1).unwrap().split("\n}\n").next().unwrap();
    let name = |l: &'static str| l.strip_prefix("    ").filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()));
    body.lines().filter_map(name).map(|l| l.split([' ', '(', ',']).next().unwrap()).collect()
}

#[test]
fn every_kind_of_edit_is_made_by_hand_and_by_a_program() {
    let named: BTreeSet<&str> = WAYS.iter().map(|w| w.0).collect();
    assert_eq!(named, kinds().into_iter().collect(), "the edits of the book, and those with a line here");
    assert_eq!(named.len(), WAYS.len(), "each has one line");
    let catalogue = Catalogue::with(&ENTRIES);
    let mut wrong = Vec::new();
    for (kind, hand, call) in WAYS {
        let page = |file: &str, words: &str| file.contains(words);
        let made = match hand {
            Run(id) => hosted(&catalogue).any(|c| c.id == *id),
            Drawings(words) => page(page!("sheetlist.js"), words),
            Folders(words) => page(page!("folders.js"), words),
            Sheet(words) => page(page!("sheet.js"), words),
            Hung(words) => page(page!("hung.js"), words),
            Layers(words) => page(page!("layerlist.js"), words) || page(page!("layersettings.js"), words),
            Family(words) => page(page!("family.js"), words),
            Views(words) => page(page!("viewkey.js"), words),
            Scenes(words) => page(page!("scenes.js"), words),
            Materials(words) => page(page!("materials.js"), words),
            LineTypes(words) => page(page!("linetype.js"), words),
            Recipes(words) => page(page!("recipes.js"), words),
            Not(plan) => !plan.is_empty(),
        };
        if !made {
            wrong.push(format!("{kind}: the hand has no such way"));
        }
        let row = ARGUMENTS.rows.iter().any(|r| r.id == *call) && table::all().any(|c| c.id == *call);
        if !row && !call.starts_with("none: ") {
            wrong.push(format!("{kind}: no row {call} for a program"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
