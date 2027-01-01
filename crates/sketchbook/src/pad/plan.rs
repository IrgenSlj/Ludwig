//! The plan of a program that works together with the person (V510, V525): its steps stand in the AI window, where the person leaves
//! one out, moves it up or takes it over. Nothing is drawn until they press Start, once for the whole plan. What they start is a
//! line of theirs to the program like any other, so it is given as surely as those ([`super::exchange`]).

use super::exchange::Voice;
use super::{Pad, PadError};
use ludwig_book::json::{Out, ToJson, names};

/// The most steps of a plan: a list one takes in at a look.
const STEPS: usize = 8;
/// The longest name of a step, in characters.
const LONGEST: usize = 120;

/// Who does a step.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Does {
    #[default]
    Program,
    Person,
    /// It is left out.
    Nobody,
}

names!(Does { Program: "program", Person: "person", Nobody: "nobody" });

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlanStep {
    pub text: String,
    pub does: Does,
}

impl ToJson for PlanStep {
    fn write(&self, out: &mut Out) {
        out.obj().field("text", &self.text).field("does", &self.does);
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    /// The step that the program is at, from 0.
    pub at: Option<usize>,
    /// The line with which the person started it.
    started: Option<u64>,
    /// As the program said it.
    said: Vec<String>,
}

impl ToJson for Plan {
    fn write(&self, out: &mut Out) {
        out.obj().field("steps", &self.steps).field_if(self.started(), "started", &true).field_if(
            self.at.is_some(),
            "at",
            &self.at,
        );
    }
}

impl Plan {
    pub fn started(&self) -> bool {
        self.started.is_some()
    }

    /// What the program hears when it is started: that alone, or all steps by their numbers where the person changed something.
    fn start(&self) -> String {
        let same = self.steps.iter().map(|s| &s.text).eq(&self.said);
        if same && self.steps.iter().all(|s| s.does == Does::Program) {
            return "Start.".into();
        }
        let mut all = String::from("Start, with this plan:");
        for (i, step) in self.steps.iter().enumerate() {
            let does = match step.does {
                Does::Program => "",
                Does::Person => " (I do this)",
                Does::Nobody => " (leave it out)",
            };
            all += &format!("\n{}. {}{does}", i + 1, step.text);
        }
        all
    }
}

impl Pad {
    /// The program says its plan, which waits for the person's Start. One that it says again, as its answer was lost, stands as they have it.
    pub(super) fn program_plans(&mut self, steps: Vec<String>) {
        let short = |s: String| s.trim().chars().take(LONGEST).collect::<String>();
        let said: Vec<String> = steps.into_iter().map(short).filter(|s| !s.is_empty()).take(STEPS).collect();
        let heard = |n: u64| self.exchange.was_read(n);
        if said.is_empty() || self.planned.as_ref().is_some_and(|p| p.said == said && !p.started.is_some_and(heard)) {
            return;
        }
        let steps = said.iter().map(|text| PlanStep { text: text.clone(), does: Does::Program }).collect();
        self.planned = Some(Plan { steps, said, ..Plan::default() });
        self.changed.chrome = true;
        self.comes_to_person();
    }

    /// The person moves a step of the plan `to` another place, says who does it, or starts the plan. Once started it stays as it is.
    pub(super) fn change_plan(
        &mut self,
        step: Option<u32>,
        to: Option<u32>,
        does: Option<Does>,
        start: bool,
    ) -> Result<(), PadError> {
        let no = PadError::Invalid("no such step in a plan that waits for Start");
        let Some(plan) = self.planned.as_mut().filter(|p| !p.started()) else { return Err(no) };
        let to = to.map(|to| to as usize);
        if let Some(at) = step.map(|at| at as usize) {
            let last = plan.steps.len();
            if at >= last || to.is_some_and(|to| to >= last) {
                return Err(no);
            }
            let mut moved = plan.steps.remove(at);
            moved.does = does.unwrap_or(moved.does);
            plan.steps.insert(to.unwrap_or(at), moved);
        }
        self.changed.chrome = true;
        if start {
            self.start_plan();
        }
        Ok(())
    }

    /// Starts the plan that waits, if one does.
    pub(super) fn start_plan(&mut self) {
        let Some(start) = self.planned.as_ref().filter(|p| !p.started()).map(Plan::start) else { return };
        let n = self.exchange.add(Voice::Person, &start).then_some(self.exchange.last);
        if let Some(plan) = &mut self.planned {
            plan.started = n;
        }
    }

    /// Why the program may not draw `step` of its plan, from 1, or anything where it names none: in a word that it is told. Where it may,
    /// that is the step it is at.
    pub(super) fn plan_holds(&mut self, step: Option<u32>) -> Option<&'static str> {
        let Some(plan) = &mut self.planned else { return Some("none") };
        if !plan.started() {
            return Some("waits");
        }
        let at = step?.wrapping_sub(1) as usize;
        match plan.steps.get(at).map(|s| s.does) {
            None => return Some("unknown"),
            Some(Does::Person) => return Some("person"),
            Some(Does::Nobody) => return Some("nobody"),
            Some(Does::Program) => {}
        }
        self.changed.chrome |= plan.at != Some(at);
        plan.at = Some(at);
        None
    }
}
