//! Tasks for an agent, taken from the house, each with its known answer (FH6; `fixtures/agent/house.json`). The answer is
//! what stands in the book at the end, by volume and extent, whatever commands made it.

use crate::build::House;

use ludwig_book::frame::Frame;
use ludwig_book::model::Book;
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::pad::Play;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// Two sizes are one within this, mm: a task gives three decimals.
const NEAR: f64 = 0.01;

#[derive(Deserialize)]
struct Tasks {
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
struct Task {
    id: String,
    /// What the agent is asked.
    task: String,
    /// One right way, as a script to play.
    calls: Value,
    solids: Vec<Wanted>,
}

/// A solid that should stand, or a field of them.
#[derive(Deserialize)]
struct Wanted {
    volume: f64,
    min: [f64; 3],
    max: [f64; 3],
    #[serde(default = "one")]
    columns: usize,
    #[serde(default = "one")]
    rows: usize,
    #[serde(default)]
    spacing: [f64; 2],
}

fn one() -> usize {
    1
}

/// A solid where it stands.
#[derive(Clone, Copy, Debug)]
pub struct Stands {
    pub volume: f64,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Stands {
    pub fn is(&self, other: &Self) -> bool {
        let ends = |s: &Self| [s.min, s.max].concat();
        // A volume may be off by what the sizes may be.
        let area = |s: &Self| {
            let [a, b, c] = [0, 1, 2].map(|i| s.max[i] - s.min[i]);
            2.0 * (a * b + b * c + c * a)
        };
        ends(self).iter().zip(ends(other)).all(|(a, b)| (a - b).abs() <= NEAR)
            && (self.volume - other.volume).abs() <= NEAR * area(other)
    }
}

fn tasks() -> Vec<Task> {
    let all: Tasks =
        serde_json::from_str(include_str!("../../../../fixtures/agent/house.json")).expect("the tasks read");
    all.tasks
}

impl Task {
    fn wanted(&self) -> Vec<Stands> {
        let field = |w: &Wanted| {
            let (min, max, volume, [dx, dy]) = (w.min, w.max, w.volume, w.spacing);
            let at = (0..w.rows).flat_map(|r| (0..w.columns).map(move |c| (c, r))).collect::<Vec<_>>();
            at.into_iter().map(move |(c, r)| {
                let to = |p: [f64; 3]| [p[0] + dx * c as f64, p[1] + dy * r as f64, p[2]];
                Stands { volume, min: to(min), max: to(max) }
            })
        };
        self.solids.iter().flat_map(field).collect()
    }

    /// How many solids are right, of how many: those asked for, or those made where there are more.
    fn score(&self, book: &Book) -> (usize, usize) {
        let (mut made, wanted) = (standing(book), self.wanted());
        let of = made.len().max(wanted.len());
        let right =
            wanted.iter().filter(|w| made.iter().position(|m| m.is(w)).map(|at| made.swap_remove(at)).is_some());
        (right.count(), of)
    }
}

/// Every solid that shows, at each of its places. One the kernel cannot make stands nowhere.
pub fn standing(book: &Book) -> Vec<Stands> {
    let mut solids = Solids::new(Box::new(SolidKernel::default()));
    solids.follow(book);
    let used: BTreeSet<&str> = book.parts.iter().flat_map(|p| &p.def.with).map(|w| w.part.0.as_str()).collect();
    let mut all = Vec::new();
    for part in book.parts.iter().filter(|p| !p.meta.deleted && !used.contains(p.id().0.as_str())) {
        let Some(Ok(made)) = solids.part(&part.id()) else { continue };
        let of = made.shape.measures;
        for place in part.def.places.iter() {
            let Frame::Plane { origin, u, v } = place.frame else { continue };
            let up = [u.y * v.z - u.z * v.y, u.z * v.x - u.x * v.z, u.x * v.y - u.y * v.x];
            let world = |x: f64, y: f64, z: f64| {
                [
                    origin.x + x * u.x + y * v.x + z * up[0],
                    origin.y + x * u.y + y * v.y + z * up[1],
                    origin.z + x * u.z + y * v.z + z * up[2],
                ]
            };
            let (lo, hi) = (of.min, of.max);
            let ends = |i: usize| [lo[i], hi[i]];
            let corners: Vec<[f64; 3]> = ends(0)
                .into_iter()
                .flat_map(|x| ends(1).into_iter().flat_map(move |y| ends(2).map(|z| (x, y, z))))
                .map(|(x, y, z)| world(x, y, z))
                .collect();
            let end =
                |pick: fn(f64, f64) -> f64| [0, 1, 2].map(|i| corners.iter().map(|c| c[i]).reduce(pick).expect("8"));
            all.push(Stands { volume: of.volume_mm3, min: end(f64::min), max: end(f64::max) });
        }
    }
    all
}

/// Each task can be done with the table's calls, its answer is what they make, and no other task's book passes for it.
#[test]
fn each_task_has_one_answer_and_the_calls_make_it() {
    let tasks = tasks();
    let books: Vec<Book> = tasks
        .iter()
        .map(|t| {
            let mut h = House::of("A task");
            let mut play = Play::read(&t.calls.to_string()).expect("it reads");
            h.pad.stage(&play).expect("an empty drawing");
            while h.pad.play(&mut play).unwrap_or_else(|e| panic!("{}: {e}", t.id)).is_some() {}
            h.book().clone()
        })
        .collect();
    for (at, task) in tasks.iter().enumerate() {
        assert!(!task.task.is_empty());
        for (other, book) in books.iter().enumerate() {
            let (right, of) = task.score(book);
            assert_eq!(right == of, at == other, "{} by the book of {}: {right} of {of}", task.id, tasks[other].id);
        }
        // One more solid than asked is not the answer.
        let mut twice = books[at].clone();
        let mut more = twice.parts[0].clone();
        more.meta.id = "more-1".into();
        twice.parts.push(more);
        let (right, of) = task.score(&twice);
        assert!(right < of, "{}: {right} of {of} with a solid too many", task.id);
    }
}

/// Scores what an agent drew: `HOUSE_TASKS=<folder> cargo test -p ludwig-cli --test house scores -- --ignored --nocapture`, the
/// folder with a book `<task>.json` for each task that was run.
#[test]
#[ignore = "it reads books that an agent drew"]
fn scores() {
    let folder = std::env::var("HOUSE_TASKS").expect("HOUSE_TASKS: a folder of books");
    for task in tasks() {
        let Ok(text) = std::fs::read_to_string(Path::new(&folder).join(format!("{}.json", task.id))) else { continue };
        let (right, of) = Book::from_json(&text).map_or((0, 0), |book| task.score(&book));
        println!("{}: {right} of {of} solids right", task.id);
    }
}
