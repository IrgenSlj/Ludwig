//! `draw`: a step in one call (OC11f). It proposes and commits in one, waits for the person where a commit would, and
//! answers with what stands now, the revision and the sheet, so that the next step needs no look in between.

use super::{CallError, Table, refuse};
use crate::port::Document;
use serde_json::{Value, json};

/// The last step asked for, kept so that the same call sent again goes on with it: an answer can be lost on its way, or the
/// person still be thinking, and it must never be drawn twice.
#[derive(Clone, Debug)]
pub(super) struct Drawing {
    args: Value,
    proposal: String,
    /// What the step makes and changes.
    record: Value,
    /// What it does, in the line for the person.
    summary: String,
    /// What was answered once it was drawn.
    answer: Option<Value>,
    /// The page fell silent before it said whether the step was drawn.
    silent: bool,
}

/// How often a step is made anew for a person who draws between its proposal and its commit.
const ANEW: usize = 5;

/// The refusals after which a step may still be drawn, or be drawn already. After any other the same call is a new step.
const OPEN: [&str; 5] = [THINKS, "no_answer", "no_page", "bad_answer", "save_uncertain"];
/// The person has the step before them still.
const THINKS: &str = "not_answered";

impl Table {
    pub(super) fn draw(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, CallError> {
        let asked = self.drawing.take_if(|d| d.args == *args);
        if let Some(answer) = asked.as_ref().and_then(|d| d.answer.clone()) {
            self.drawing = asked;
            let mut answer = answer;
            answer["again"] = json!(
                "This very call was drawn before and is not drawn twice: for another like it, name the new revision."
            );
            return Ok(answer);
        }
        let mut step = match asked {
            Some(step) => step,
            None => self.made(doc, args)?,
        };
        let mut left = ANEW;
        loop {
            let (commit, waited) = (json!({"proposal": step.proposal}), step.record["waits"] == true);
            self.drawing = Some(step);
            let why = match self.commit(doc, &commit) {
                // A document that kept the receipt of a lost answer gives the revision alone.
                Ok(done) => return Ok(if done["drawn"] == true { done } else { self.drawn(doc, &done) }),
                Err(CallError::Refused(why)) => why,
                Err(other) => return Err(other),
            };
            self.drawing.take_if(|_| !OPEN.contains(&why.code));
            if let Some(step) = &mut self.drawing {
                step.silent = why.code != THINKS;
            }
            // The person drew between the two: the document says whether the step still holds, and makes it anew.
            if why.code != "stale" || waited || left == 0 {
                return Err(why.into());
            }
            left -= 1;
            step = self.made(doc, args)?;
        }
    }

    /// The step of a call, proposed and all its checks passed.
    fn made(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Drawing, CallError> {
        // The call names its sheet: that is where it works.
        if let Some(sheet) = args["sheet"].as_str()
            && self.session.is_some()
            && sheet != doc.sheet()
        {
            doc.open(sheet)?;
        }
        let mut proposed = self.propose(doc, args)?;
        let pending = self.proposed.as_ref().expect("just proposed");
        if !pending.ok {
            let why = format!("nothing is drawn: {}", pending.summary);
            self.proposed = None;
            return Err(refuse("check_failed", why).into());
        }
        Ok(Drawing {
            args: args.clone(),
            proposal: pending.id.clone(),
            record: proposed["record"].take(),
            summary: pending.summary.clone(),
            answer: None,
            silent: false,
        })
    }

    /// What became of the last step, told with the call after it, where its own answer never came (V463). The same call sent
    /// again tells it by itself.
    pub(super) fn became(&mut self, doc: &mut dyn Document, tool: &str, args: &Value) -> Option<String> {
        let step = self.drawing.take_if(|d| d.answer.is_none() && !(tool == "draw" && d.args == *args))?;
        let did = &step.summary;
        match doc.receipt(&step.proposal) {
            Ok(Some(revision)) => {
                let said = format!("The step before this call was drawn, as revision {revision}: {did}");
                self.drawn.push(step.summary);
                Some(said)
            }
            Ok(None) if step.silent => Some(format!("The step before this call was not drawn: {did}")),
            Err(why) if why.code == "wrong_session" => Some(format!(
                "The drawing was opened anew since the step before this call, which may have been drawn: {did}"
            )),
            // The person thinks still, or the page is silent still.
            _ => {
                self.drawing = Some(step);
                None
            }
        }
    }

    /// What is answered when `proposal` is committed: for a step in one call, all that stands now.
    pub(super) fn committed(&mut self, doc: &mut dyn Document, proposal: &str, revision: u64) -> Value {
        let done = json!({"proposal": proposal, "revision": revision});
        if self.drawing.as_ref().is_some_and(|d| d.proposal == proposal) { self.drawn(doc, &done) } else { done }
    }

    /// What was drawn, for its answer. A drawing that the step made is in hand from now on, as after a person's own.
    fn drawn(&mut self, doc: &mut dyn Document, done: &Value) -> Value {
        let Some(step) = &mut self.drawing else { return done.clone() };
        if let Some(new) = step.record["opens"].as_str() {
            doc.open(new).ok(); // not there any more: the answer says where the document is
        }
        let mut answer = json!({"drawn": true, "revision": done["revision"], "sheet": doc.sheet()});
        let mut told = false;
        for (key, said) in step.record.as_object_mut().map(std::mem::take).into_iter().flatten() {
            let said = if key == "reach" { further(said, &answer) } else { said };
            let news = match &said {
                Value::Array(list) => !list.is_empty(),
                Value::Object(fields) => !fields.is_empty(),
                _ => true,
            };
            // The checks all passed, or nothing would have been drawn.
            if news
                && !matches!(
                    key.as_str(),
                    "base" | "proposal" | "sheet" | "ok" | "checks" | "deletes" | "waits" | "opens"
                )
            {
                told |= key != "revision";
                answer[key] = said;
            }
        }
        for (name, parts) in doc.effects(&step.args.to_string()) {
            answer[name] = parts;
        }
        // A step that shows on no sheet, and one taken back, are told in the line for the person.
        if step.args["row"] == "undo" {
            let was = self.drawn.pop().map_or_else(String::new, |was| format!(" That was: {was}"));
            answer["did"] = json!(format!("{}{was}", step.summary));
        } else {
            if !told {
                answer["did"] = json!(step.summary);
            }
            self.drawn.push(step.summary.clone());
        }
        step.answer = Some(answer.clone());
        answer
    }
}

/// What a step reaches beyond the items the answer tells of already. A line that a drawing derives from a solid has an id
/// that no call takes, and a large house has hundreds: the solid is told instead.
fn further(mut reach: Value, answer: &Value) -> Value {
    let told = |id: &Value| {
        ["made", "changed"].iter().any(|k| answer[k].as_array().is_some_and(|a| a.iter().any(|i| i["id"] == *id)))
            || answer["removed"].as_array().is_some_and(|a| a.contains(id))
    };
    if let Some(edges) = reach["edges"].as_array_mut() {
        let derived = |id: &Value| id.as_str().is_some_and(|id| id.contains('/'));
        edges.retain(|edge| !told(&edge["item"]) && !derived(&edge["item"]));
    }
    if let Some(fields) = reach.as_object_mut() {
        fields.retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
    }
    reach
}
