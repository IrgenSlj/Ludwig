//! The port over a 2D pad session (`docs/PLANE.md` 3.2, D5): the session's own call and commit, on the rows its
//! catalogue offers with a call.

use crate::port::{Document, Proposed, Refusal, Row};
use ludwig_sketchbook::json;
use ludwig_sketchbook::pad::{Pad, PadError, Request};
use ludwig_sketchbook::tool::catalogue::Kind;
use serde_json::Value;

impl Document for Pad {
    fn revision(&self) -> u64 {
        Pad::revision(self)
    }

    fn rows(&self) -> Vec<Row> {
        self.catalogue()
            .entries()
            .iter()
            .filter(|e| matches!(e.kind, Kind::Plug(plug) if plug.call.is_some()))
            .map(|e| Row { id: e.id, name: e.name })
            .collect()
    }

    fn propose(&mut self, request: &Value) -> Result<Proposed, Refusal> {
        let request: Request = json::from_str(&request.to_string())
            .map_err(|e| Refusal { code: "bad_request", message: e.to_string() })?;
        let proposal = self.call(&request.id, &request.args, request.checks).map_err(refusal)?;
        let record = serde_json::from_str(&json::to_string(proposal))
            .map_err(|e| Refusal { code: "bad_record", message: e.to_string() })?;
        Ok(Proposed { id: proposal.id.clone(), base: proposal.base, ok: proposal.ok(), record })
    }

    fn commit(&mut self, base: u64, id: &str) -> Result<u64, Refusal> {
        self.commit_proposal(base, id).map_err(refusal)?;
        Ok(Pad::revision(self))
    }
}

/// The session's error as a refusal: its kind as the code.
fn refusal(e: PadError) -> Refusal {
    let code = match &e {
        PadError::UnknownTool(_) => "unknown_row",
        PadError::NoSheet(_) => "no_sheet",
        PadError::Format(_) => "bad_request",
        PadError::Edit(_) => "refused_by_book",
        PadError::Invalid(_) => "invalid",
        PadError::Call(_) => "refused",
    };
    Refusal { code, message: e.to_string() }
}
