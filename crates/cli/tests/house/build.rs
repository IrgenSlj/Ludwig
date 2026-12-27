//! The house as it is built: a session that takes the table's calls, one after the other, and the solids that follow.

use crate::survey::{Rect, Survey};

use ludwig_agent::pad::PadDocument;
use ludwig_agent::port::{Document, Query};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Book, Part, PartId, PlaceId, Sheet};
use ludwig_drafting::ENTRIES;
use ludwig_engine::beside::Standing;
use ludwig_engine::cut::follower;
use ludwig_engine::solids::{Shape, Solids};
use ludwig_engine::view::View;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::pad::{Command, Config, Pad, Proposal};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub struct House {
    pub survey: Survey,
    pub pad: Pad,
    solids: Solids,
    /// The rows used so far.
    rows: BTreeSet<String>,
    script: Script,
}

/// An outline on the plan.
pub enum Outline {
    Rect(Rect),
    /// Corners in order.
    Corners(Vec<(f64, f64)>),
}

/// What a part is of, by its name in the catalogue, as the survey's table of materials has it. The first word that fits
/// tells; a part the survey says nothing of has none.
fn material(name: &str) -> Option<&'static str> {
    const OF: [(&str, &[&str]); 4] = [
        ("LW-GLASS", &["Pane", "Hopper pane", "Door panes"]),
        ("LW-CONCRETE", &["House floor bed", "Terrace floor bed", "Roof bed"]),
        (
            "LW-METAL",
            &[
                "House column",
                "Terrace column",
                "Floor girder",
                "Roof girder",
                "Terrace girder",
                "Cornice",
                "Rails",
                "Sill",
                "Corner bar",
                "Bars",
                "Door post",
                "Hopper",
                "Door stiles",
                "Door, ",
                "Upper stair, bars",
                "Lower stair, bars",
                "Upper stair, landing, plate",
                "Upper stair, treads, plate",
                "Lower stair, treads, plate",
            ],
        ),
        ("LW-STONE", &["Porch paving", "Room paving", "Terrace paving", "Upper stair, ", "Lower stair, "]),
    ];
    OF.iter().find(|(_, names)| names.iter().any(|n| name.starts_with(n))).map(|(of, _)| *of)
}

/// The calls as they are made, written down so that they can be played again (`ludwig_sketchbook::pad::Play`).
#[derive(Default)]
struct Script {
    chapters: Vec<(String, Vec<Value>)>,
    /// Each thing made, by id, and what a later step calls it.
    made: BTreeMap<String, String>,
    steps: usize,
    /// The figure the last step drew on.
    on: String,
}

impl Script {
    fn step(&mut self, row: &str, args: &Value, on: &str, things: Vec<String>) {
        let mut step = json!({ "id": row, "args": self.named(args) });
        if self.on != on {
            step["sheet"] = json!(on);
            self.on = on.to_owned();
        }
        if let Some((_, steps)) = self.chapters.last_mut() {
            steps.push(step);
        }
        for (nth, id) in things.into_iter().enumerate() {
            let name = if nth == 0 { format!("step:{}", self.steps) } else { format!("step:{}.{nth}", self.steps) };
            self.made.insert(id, name);
        }
        self.steps += 1;
    }

    /// The arguments with each id as the step's name that made it.
    fn named(&self, args: &Value) -> Value {
        match args {
            Value::String(s) => json!(self.made.get(s).unwrap_or(s)),
            Value::Array(all) => all.iter().map(|v| self.named(v)).collect(),
            Value::Object(all) => Value::Object(all.iter().map(|(k, v)| (k.clone(), self.named(v))).collect()),
            _ => args.clone(),
        }
    }
}

impl House {
    pub fn new() -> Self {
        Self::of("Steel house")
    }

    /// Another project, built the same way.
    pub fn of(project: &str) -> Self {
        Self::with(project, 1951)
    }

    /// The same in a session of its own, whose ids begin with `seed`.
    pub fn with(project: &str, seed: u32) -> Self {
        let config = Config { project: project.into(), seed, epoch_ms: 0.0, catalogue: Catalogue::with(&ENTRIES) };
        Self {
            survey: Survey::read(),
            pad: Pad::new(config),
            solids: Solids::new(Box::new(SolidKernel::default())),
            rows: BTreeSet::new(),
            script: Script::default(),
        }
    }

    /// Runs a row of the table as a program does, through its own port and the limits there: a proposal, then its yes.
    pub fn call(&mut self, row: &str, args: &Value) -> Proposal {
        let mut port = PadDocument::new(&mut self.pad);
        let scope = port.inspect(Query::Levels { offset: 0 }).expect("it reads").scope;
        let asked = port.propose(&scope, &json!({ "id": row, "args": args }));
        let id = asked.unwrap_or_else(|e| panic!("{row} {args}: {}", e.message)).id;
        let made = port.pad().proposal().expect("proposed").clone();
        // As it is before the call, which may name the sheet anew.
        let (book, things) = (port.pad().book(), made.things(port.pad().book()));
        let on = book.sheets.iter().find(|s| s.id().0 == scope.sheet).expect("it is open").head.name.clone();
        port.commit(&scope, &id).unwrap_or_else(|e| panic!("{row} {args}: {}", e.message));
        self.script.step(row, args, &on, things);
        self.rows.insert(row.into());
        made
    }

    /// A new figure on the plan, to draw on.
    pub fn figure(&mut self, name: &str) {
        self.call("new_figure", &json!({ "name": name }));
        self.open(name);
    }

    /// Goes to a sheet by its name: the next calls draw on it.
    pub fn open(&mut self, name: &str) {
        let sheet = self.sheet(name).id();
        self.pad.command(Command::Select { sheet: sheet.0 }).expect("it opens");
    }

    pub fn book(&self) -> &Book {
        self.pad.book()
    }

    pub fn sheet(&self, name: &str) -> &Sheet {
        self.pad.book().sheets.iter().find(|s| s.head.name == name).unwrap_or_else(|| panic!("no sheet {name}"))
    }

    /// A section along a line of the open figure, to draw on: x runs along the line, y up.
    pub fn section(&mut self, name: &str, from: (f64, f64), to: (f64, f64)) {
        self.call("section", &json!({ "from": from, "to": to, "name": name }));
        self.open(name);
    }

    fn outline(&mut self, outline: &Outline) -> String {
        let made = match outline {
            Outline::Rect(Rect(w, s, e, n)) => self.call("rectangle", &json!({ "corners": [[w, s], [e, n]] })),
            Outline::Corners(at) => self.call("polyline", &json!({ "refs": at, "closed": true })),
        };
        path(&made)
    }

    /// A solid from level to level, its outline drawn on the open figure: once, or at each offset from there.
    pub fn solid(
        &mut self,
        name: &str,
        role: &str,
        outline: &Outline,
        hole: Option<Rect>,
        (from, to): (f64, f64),
        at: &[(f64, f64, f64)],
    ) -> PartId {
        let hole = hole.map(|h| self.outline(&Outline::Rect(h)));
        let outline = self.outline(outline);
        let origins: Vec<[f64; 3]> = at.iter().map(|&(x, y, z)| [x, y, from + z]).collect();
        let holes: Vec<String> = hole.into_iter().collect();
        self.call(
            "extrude",
            &json!({ "outline": outline, "holes": holes, "depth": to - from, "name": name, "origins": origins }),
        );
        let id = self.part(name).id();
        let mut said = json!({ "part": id.0, "role": role });
        if let Some(material) = material(name) {
            said["material"] = json!(material);
        }
        self.call("describe", &said);
        id
    }

    /// Changes a part that is made: cut by others, joined with them, or hollowed out.
    pub fn change(&mut self, row: &str, name: &str, mut fields: Value) {
        fields["part"] = json!(self.part(name).id().0);
        self.call(row, &fields);
    }

    /// Cut by another part, or joined with it: the other is then used up.
    pub fn combine(&mut self, row: &str, name: &str, with: &str) {
        let with = self.part(with).id().0;
        self.change(row, name, json!({ "with": [with] }));
    }

    pub fn part(&self, name: &str) -> &Part {
        self.pad.book().parts.iter().find(|p| p.def.name == name).unwrap_or_else(|| panic!("no part {name}"))
    }

    /// The part's exact solid, before it is placed.
    pub fn shape(&mut self, name: &str) -> &Shape {
        self.solids.follow(self.pad.book());
        let id = self.part(name).id();
        &self.solids.part(&id).expect("followed").as_ref().unwrap_or_else(|e| panic!("{name}: {e}")).shape
    }

    /// Every solid of the project, or of one read from a file, built anew by an engine of its own: its name, then its places,
    /// measures, edges and mesh, each number to its last bit.
    pub fn solids_to_the_bit(&self, of: Option<&Book>) -> Vec<(String, String)> {
        let book = of.unwrap_or(self.pad.book());
        let mut solids = Solids::new(Box::new(SolidKernel::default()));
        solids.follow(book);
        // One that another was made with is part of that one.
        let built = |p: &Part| {
            let made = solids.part(&p.id())?.as_ref();
            let shape = &made.unwrap_or_else(|e| panic!("{}: {e}", p.def.name)).shape;
            // Rust writes a number so that it reads back as the same one.
            let all = (&p.def.places, &shape.measures, &shape.edges, &shape.mesh, &shape.faces, shape.pieces);
            Some((p.def.name.clone(), format!("{all:?}")))
        };
        book.parts.iter().filter(|p| !p.meta.deleted).filter_map(built).collect()
    }

    /// Where a part stands once more: the origin of its figure there.
    pub fn origin(&self, name: &str, nth: usize) -> [f64; 3] {
        let Frame::Plane { origin, .. } = self.part(name).def.places[nth].frame else {
            panic!("{name} stands on no plane")
        };
        [origin.x, origin.y, origin.z]
    }

    /// The levels a part stands between, at its first place.
    pub fn levels(&mut self, name: &str) -> [f64; 2] {
        let foot = self.origin(name, 0)[2];
        let made = self.shape(name).measures;
        [foot + made.min[2], foot + made.max[2]]
    }

    /// Every two parts that share room, or that the kernel cannot judge: at each part's first place and its last.
    pub fn clashes(&mut self) -> Vec<String> {
        self.solids.follow(self.pad.book());
        let parts = &self.pad.book().parts;
        let used: BTreeSet<&str> = parts.iter().flat_map(|p| &p.def.with).map(|w| w.part.0.as_str()).collect();
        let whole = parts.iter().filter(|p| !used.contains(p.id().0.as_str()));
        let ends = |p: &Part| BTreeSet::from([p.def.places[0].id, p.def.places[p.def.places.len() - 1].id]);
        let names: Vec<(PartId, String, BTreeSet<PlaceId>)> =
            whole.map(|p| (p.id(), p.def.name.clone(), ends(p))).collect();
        let name = |id: &PartId| names.iter().find(|n| n.0 == *id).map_or("", |n| n.1.as_str());
        let mut found = Vec::new();
        for (id, own, places) in &names {
            for place in places {
                for b in self.solids.beside(id, *place).unwrap_or_else(|e| panic!("{own}: {e}")) {
                    if matches!(b.how, Standing::Clashing { .. } | Standing::Unjudged(_)) {
                        found.push(format!("{own} {} and {} {}: {:?}", place.0, name(&b.part), b.place.0, b.how));
                    }
                }
            }
        }
        found
    }

    /// Keeps a place to look at the solids from.
    pub fn view(&mut self, name: &str, stand: &Value) {
        self.call("view", &json!({ "kept": name, "stand": stand }));
    }

    /// The name of the part under a point of a screen that looks from a kept view, the point as shares of the screen; empty
    /// where there is none.
    pub fn under(&mut self, view: &str, [w, h]: [f64; 2], at: [f64; 2]) -> String {
        self.solids.follow(self.pad.book());
        let mut look = View::new(w, h);
        look.look_from(&self.pad.book().eye_named(view, None).expect("a kept view").def.stand);
        let pick = look.pick(self.solids.parts(), [at[0] * w, at[1] * h]);
        let name = |id| self.pad.book().parts.iter().find(|p| p.id() == id).map(|p| p.def.name.clone());
        pick.and_then(|p| name(p.part)).unwrap_or_default()
    }

    /// The book as a file, its section cut by the kernel as the page would: then the page has nothing to add to it.
    pub fn file(&mut self) -> String {
        self.cut();
        self.pad.book().to_json()
    }

    /// Draws every section, elevation and floor plan from the solids; from here on they follow each call.
    pub fn cut(&mut self) {
        self.pad.follow_with(follower(Box::new(SolidKernel::default())));
        self.pad.follow();
    }

    /// The calls from here on are a chapter of this title.
    pub fn chapter(&mut self, title: &str) {
        self.script.chapters.push((title.to_owned(), Vec::new()));
    }

    /// The chapters as a file that can be played, a step to a line.
    pub fn script(&self) -> String {
        let chapter = |(title, steps): &(String, Vec<Value>)| {
            let steps: Vec<String> = steps.iter().map(Value::to_string).collect();
            format!("{{\"title\":{},\"steps\":[\n{}\n]}}", json!(title), steps.join(",\n"))
        };
        let chapters: Vec<String> = self.script.chapters.iter().map(chapter).collect();
        format!("{{\"project\":{},\"chapters\":[\n{}\n]}}\n", json!(self.book().project), chapters.join(",\n"))
    }

    /// The rows the calls went through.
    pub fn rows(&self) -> Vec<&str> {
        self.rows.iter().map(String::as_str).collect()
    }
}

/// The id of the path a call made.
pub fn path(made: &Proposal) -> String {
    let id = made.edits.iter().find_map(|e| match e {
        ludwig_book::edit::Edit::Add { id, .. } => Some(id.0.clone()),
        _ => None,
    });
    id.expect("a path")
}

/// Where a solid stands that stands once.
pub const ONCE: [(f64, f64, f64); 1] = [(0.0, 0.0, 0.0)];

/// Two sizes in mm, volumes too, agree but for the arithmetic's last digits.
pub fn near(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{what}: {got} for {want}");
}
