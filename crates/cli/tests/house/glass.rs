//! Chapter 3, the glass: panes from floor to ceiling between steel bars on four sides, the double door in the west side and
//! two hopper windows at the foot of the east side.

use crate::build::{House, ONCE, Outline, near};
use crate::survey::{Rect, Survey};

/// Where the glass stands: the middle of its bars on the four sides, the bars, and the levels.
struct Glass {
    line: Rect,
    /// A bar along the glass and across it, and the pane's thickness.
    bar: f64,
    depth: f64,
    pane: f64,
    /// Behind a column, a bar on each side of its middle: from here to there.
    pair: [f64; 2],
    /// The steel below and above, and the room between the rails on them.
    steel: (f64, f64),
    clear: (f64, f64),
    /// The door's opening between its posts, and the posts' outer faces, from the south.
    door: [f64; 2],
    posts: [f64; 2],
}

impl Glass {
    fn of(s: &Survey) -> Self {
        let size = |name: &str| s.size(&format!("/scaled/glazing/{name}"));
        let pair = |at: &str| [0, 1].map(|i| s.sizes(at)[i]);
        let (depth, rail) = (size("depth"), size("rail"));
        let (edge, steel) = (s.house().inset(depth / 2.0), (s.girder("house").1, s.roof().0));
        Self {
            line: Rect(s.west_glass(), edge.1, edge.2, edge.3),
            bar: size("bar"),
            depth,
            pane: size("pane"),
            pair: pair("/scaled/glazing/bars_at_column"),
            steel,
            clear: (steel.0 + rail, steel.1 - rail),
            door: pair("/scaled/entrance/leaves"),
            posts: pair("/scaled/entrance/bars"),
        }
    }

    /// The faces of a bar that stands at `at`, along the glass.
    fn faces(&self, at: f64) -> [f64; 2] {
        [at - self.bar / 2.0, at + self.bar / 2.0]
    }

    /// What is closed along a long side: at each column the two bars and the column's flange between them, else a bar.
    fn closed(&self, s: &Survey) -> Vec<[f64; 2]> {
        let columns = s.sizes("/derived/house_columns_x");
        let at_column = |x: &f64| [x - self.pair[1], x + self.pair[1]];
        let mut all: Vec<_> = columns[1..].iter().map(at_column).collect();
        all.extend(between(&columns).into_iter().map(|x| self.faces(x)));
        ludwig_math::sorted::sort_by(&mut all, |a, b| a[0].total_cmp(&b[0]));
        all
    }
}

/// The bars in the middle between two columns.
fn between(columns: &[f64]) -> Vec<f64> {
    columns[1..].windows(2).map(|c| (c[0] + c[1]) / 2.0).collect()
}

/// The two bars of the east side, from its written chain.
fn east_bars(s: &Survey) -> [f64; 2] {
    let parts = s.sizes("/written/chains/2/parts");
    [parts[0], parts[0] + parts[1]]
}

/// Each clear opening between bars whose faces are `[from, to]`, in order.
fn openings(faces: &[[f64; 2]]) -> Vec<[f64; 2]> {
    faces.windows(2).map(|b| [b[0][1], b[1][0]]).collect()
}

pub fn build(h: &mut House) {
    let g = Glass::of(&h.survey);
    let (Rect(west, south, east, north), half, thin) = (g.line, g.depth / 2.0, g.pane / 2.0);
    let (clear, across) = (g.clear, north - south);
    let columns = h.survey.sizes("/derived/house_columns_x");
    let short = east_bars(&h.survey);

    h.figure("Bars");
    // The rails run round the room but for the door; one outline, below and above.
    let (out, within) = (g.line.inset(-half), g.line.inset(half));
    let [first, last] = g.posts;
    let outer = [(out.0, first), (out.0, out.1), (out.2, out.1), (out.2, out.3), (out.0, out.3), (out.0, last)];
    let (w, i) = (within, within.0);
    let inner = [(i, last), (i, w.3), (w.2, w.3), (w.2, w.1), (i, w.1), (i, first)];
    let round = Outline::Corners(outer.into_iter().chain(inner).collect());
    let both = [(0.0, 0.0, 0.0), (0.0, 0.0, clear.1 - g.steel.0)];
    h.solid("Rails", "window", &round, None, (g.steel.0, clear.0), &both);
    // West, where no steel edge runs below the glass, the rail stands on a sill in the gap of the paving.
    let sill = h.survey.size("/scaled/floor_edge/sill_width") / 2.0;
    let ends = h.survey.house().inset(h.survey.size("/scaled/channel/width"));
    let bed = h.survey.size("/written/house/floor_z") - h.survey.size("/written/paving/thickness");
    let sill = Outline::Rect(Rect(west - sill, ends.1, west + sill, ends.3));
    h.solid("Sill, west", "window", &sill, None, (bed, g.steel.0), &ONCE);

    // A corner steps back outside; its profile is drawn from the inner corner outwards.
    let profile = h.survey.points("/scaled/glazing/corner");
    let corners = [
        ("south-west", within.0, within.1, -1.0, -1.0),
        ("south-east", within.2, within.1, 1.0, -1.0),
        ("north-west", within.0, within.3, -1.0, 1.0),
        ("north-east", within.2, within.3, 1.0, 1.0),
    ];
    for (name, x, y, u, v) in corners {
        let corner = Outline::Corners(profile.iter().map(|(a, b)| (x + u * a, y + v * b)).collect());
        h.solid(&format!("Corner bar, {name}"), "window", &corner, None, clear, &ONCE);
    }
    let long = |[a, b]: [f64; 2]| Outline::Rect(Rect(a, south - half, b, south + half));
    let mut on_both_sides = |name: &str, bar: [f64; 2], steps: &[f64]| {
        let at: Vec<_> = steps.iter().flat_map(|x| [(*x, 0.0, 0.0), (*x, across, 0.0)]).collect();
        h.solid(name, "window", &long(bar), None, clear, &at);
    };
    let middle = between(&columns);
    let steps: Vec<f64> = middle.iter().map(|x| x - middle[0]).collect();
    on_both_sides("Bars, long sides", g.faces(middle[0]), &steps);
    let apart = g.pair[0] + g.pair[1];
    let steps: Vec<f64> = columns[1..].iter().flat_map(|x| [x - columns[1], x - columns[1] + apart]).collect();
    on_both_sides("Bars, at the columns", [columns[1] - g.pair[1], columns[1] - g.pair[0]], &steps);
    let [a, b] = g.faces(short[0]);
    let at = [(0.0, 0.0, 0.0), (0.0, short[1] - short[0], 0.0)];
    h.solid("Bars, east", "window", &Outline::Rect(Rect(east - half, a, east + half, b)), None, clear, &at);
    for (name, a, b) in [("Door post, south", first, g.door[0]), ("Door post, north", g.door[1], last)] {
        h.solid(name, "door", &Outline::Rect(Rect(west - half, a, west + half, b)), None, g.steel, &ONCE);
    }

    h.figure("Panes");
    let ends = |from: f64, to: f64| ([from - half, from + half], [to - half, to + half]);
    let (one, two) = ends(west, east);
    let faces: Vec<_> = [one].into_iter().chain(g.closed(&h.survey)).chain([two]).collect();
    for (i, [a, b]) in openings(&faces).into_iter().enumerate() {
        let pane = Outline::Rect(Rect(a, south - thin, b, south + thin));
        h.solid(
            &format!("Pane {}, long sides", i + 1),
            "window",
            &pane,
            None,
            clear,
            &[(0.0, 0.0, 0.0), (0.0, across, 0.0)],
        );
    }
    let (one, two) = ends(south, north);
    let upright = |x: f64, [a, b]: [f64; 2]| Outline::Rect(Rect(x - thin, a, x + thin, b));
    let bays = openings(&[one, g.faces(short[0]), g.faces(short[1]), two]);
    let cross = h.survey.sizes("/scaled/hopper/cross_bar_z");
    h.solid("Pane, east, south bay", "window", &upright(east, bays[0]), None, clear, &ONCE);
    h.solid("Pane, east, middle bay", "window", &upright(east, bays[1]), None, (cross[1], clear.1), &ONCE);
    h.solid("Pane, east, north bay", "window", &upright(east, bays[2]), None, clear, &ONCE);
    h.solid("Pane, west, south of the door", "window", &upright(west, [one[1], first]), None, clear, &ONCE);
    h.solid("Pane, west, north of the door", "window", &upright(west, [last, two[0]]), None, clear, &ONCE);

    // The hoppers: a bar across the middle bay, an upright in its middle, a pane on either side.
    h.figure("Hoppers");
    let [a, b] = bays[1];
    let foot = (clear.0, cross[0]);
    h.solid(
        "Hopper bar",
        "window",
        &Outline::Rect(Rect(east - half, a, east + half, b)),
        None,
        (cross[0], cross[1]),
        &ONCE,
    );
    let middle = g.faces((a + b) / 2.0);
    h.solid(
        "Hopper upright",
        "window",
        &Outline::Rect(Rect(east - half, middle[0], east + half, middle[1])),
        None,
        foot,
        &ONCE,
    );
    h.solid(
        "Hopper pane",
        "window",
        &upright(east, [a, middle[0]]),
        None,
        foot,
        &[(0.0, 0.0, 0.0), (0.0, middle[1] - a, 0.0)],
    );

    // Two leaves that meet in the middle, each a frame of flat steel round its glass.
    h.figure("Door");
    let [a, b] = g.door;
    let leaf = (b - a) / 2.0;
    let stile = h.survey.size("/scaled/entrance/stile");
    let glass = h.survey.sizes("/scaled/entrance/glass_z");
    let (floor, ceiling) = (h.survey.size("/written/house/floor_z"), h.survey.size("/written/house/ceiling_z"));
    let slim = g.depth / 4.0;
    let bar = |from: f64, to: f64| Outline::Rect(Rect(west - slim, from, west + slim, to));
    let all = [0.0, leaf - stile, leaf, 2.0 * leaf - stile].map(|y| (0.0, y, 0.0));
    h.solid("Door stiles", "door", &bar(a, a + stile), None, (floor, ceiling), &all);
    let leaves = [(0.0, 0.0, 0.0), (0.0, leaf, 0.0)];
    h.solid("Door, bottom rails", "door", &bar(a + stile, a + leaf - stile), None, (floor, glass[0]), &leaves);
    h.solid("Door, top rails", "door", &bar(a + stile, a + leaf - stile), None, (glass[1], ceiling), &leaves);
    h.solid("Door panes", "door", &upright(west, [a + stile, a + leaf - stile]), None, (glass[0], glass[1]), &leaves);
}

#[test]
fn the_glass_closes_the_room_from_floor_to_ceiling() {
    let mut h = House::new();
    build(&mut h);
    assert_eq!(
        h.rows(),
        ["describe", "extrude", "new_figure", "polyline", "rectangle"],
        "the commands this chapter proves"
    );
    let g = Glass::of(&h.survey);

    // The long sides' bars stand where the written chain has them, to its own half inch; it begins and ends at an outer face.
    let columns = h.survey.sizes("/derived/house_columns_x");
    let mut x = columns[0];
    let mut written = Vec::new();
    for part in h.survey.sizes("/written/chains/1/parts") {
        x += part;
        written.push(x);
    }
    near("the west glass", written[0], g.line.0 - g.depth / 2.0);
    let closed = g.closed(&h.survey);
    for ([a, b], at) in closed.iter().zip(&written[1..]) {
        assert!(((a + b) / 2.0 - at).abs() <= 0.5 * 25.4, "a bar at {}, written {at}", (a + b) / 2.0);
    }
    assert!(2.0 * g.pair[0] < h.survey.size("/scaled/column/flange_width"), "the column closes the gap of its bars");

    // On each side the panes and what stands between them add up to the room's length, with no gap.
    let wide = |h: &mut House, name: &str, axis: usize| {
        let m = h.shape(name).measures;
        m.max[axis] - m.min[axis]
    };
    let long: f64 = (1..=6).map(|i| wide(&mut h, &format!("Pane {i}, long sides"), 0)).sum();
    let steel: f64 = closed.iter().map(|[a, b]| b - a).sum();
    near("a long side", long + steel + g.depth, g.line.2 - g.line.0);
    let east: f64 = ["south", "middle", "north"].iter().map(|b| wide(&mut h, &format!("Pane, east, {b} bay"), 1)).sum();
    near("the east side", east + 2.0 * g.bar + g.depth, g.line.3 - g.line.1);
    let west = wide(&mut h, "Pane, west, south of the door", 1) + wide(&mut h, "Pane, west, north of the door", 1);
    near("the west side", west + (g.posts[1] - g.posts[0]) + g.depth, g.line.3 - g.line.1);

    // The rails close it below and above, and the door fills its opening with two leaves.
    near("below", h.levels("Rails")[0], g.steel.0);
    near("above", h.origin("Rails", 1)[2] + (g.clear.0 - g.steel.0), g.steel.1);
    let leaf = wide(&mut h, "Door panes", 1) + 2.0 * wide(&mut h, "Door stiles", 1);
    near("the door", 2.0 * leaf, g.door[1] - g.door[0]);
    let door = h.levels("Door stiles");
    near("from the floor", door[0], h.survey.size("/written/house/floor_z"));
    near("to the ceiling", door[1], h.survey.size("/written/house/ceiling_z"));
}
