//! What a client's model is told of the server when it connects: how the tools go together, and who says yes.

use super::Approval;

/// `one`: a step is one call ([`super::Server::in_one`]).
pub fn instructions(approval: Approval, window: bool, one: bool) -> String {
    let how =
        if one && approval != Approval::Propose { in_one(approval, window) } else { in_two(approval, window).into() };
    if window && approval != Approval::Propose { how + TALK } else { how }
}

/// How the person and the agent write to each other in the window.
const TALK: &str = " What the person writes to you in that window comes as person_says with the answer to your next call: do it, \
                    and answer them there with talk. End each piece of work with talk, say and wait, and go on with what they write.";

fn in_one(approval: Approval, window: bool) -> String {
    let on = if window { "the sheet the person has open, beside their hand" } else { "the book's active sheet" };
    let yes = match approval {
        Approval::Checked if window => {
            "It draws at once and the person can undo it. They watch you work: draw each part as soon as you have worked it \
             out, one thing at a time. What deletes, or changes a sheet they do not have open, waits for their yes in \
             Ludwig's window, unless their key there says otherwise."
        }
        Approval::Checked | Approval::Propose => "It draws at once.",
        Approval::Ask => "It shows the person the step and draws it only on their yes.",
        Approval::Window => {
            "It shows the person the result over their drawing and waits for their yes in Ludwig's window, unless their key \
             there says otherwise."
        }
    };
    let views = if window { " views sets what that window shows: keep what you work on in sight." } else { "" };
    let this =
        if window { " Its `person` says what they have selected or picked: that is their \"this\"." } else { "" };
    let codes = match approval {
        _ if window => {
            "after not_answered, make the same call again to go on waiting; after declined, do what the person's words ask; \
             after stale, they drew on: inspect again."
        }
        Approval::Ask => "after declined, ask the person what to change; after stale, inspect again.",
        _ => "after stale, inspect again.",
    };
    format!(
        "Ludwig draws on {on}. Call rows first: what each row does, and with ids or everyday words, how to call it. inspect \
         reads the drawing and gives the revision and sheet to measure and draw on.{this} measure reads a row such as area and \
         keeps nothing. draw runs a row, with a check on each length you intend: where a check fails nothing is drawn. {yes} \
         Its answer says what stands now and gives the revision and sheet for your next call.{views} When a call is refused, \
         read its code: {codes}"
    )
}

fn in_two(approval: Approval, window: bool) -> &'static str {
    match approval {
        Approval::Checked if window => {
            "Ludwig draws on the sheet the person has open, beside their hand. Call rows first: what each row does, and with ids \
             or everyday words, how to call it. inspect reads the drawing and gives the revision and sheet to measure and \
             propose on. measure reads a row such as area and keeps nothing. propose runs a row dry, with a check on \
             each length you intend; commit draws the proposal you name at once, only when all its checks passed, and the \
             person can undo it. They watch you work: commit each part as soon as you have worked it out, one thing at a \
             time. What deletes, or changes a sheet they do not have open, waits for their yes in Ludwig's window, unless their key there says otherwise: \
             propose then answers waits. views \
             sets what that window shows: keep what you work on in sight. When a call is refused, read its code: after \
             not_answered, commit the same proposal again to go on waiting; after declined, do what the person's words \
             ask; after stale or sheet_changed, they drew on: inspect again."
        }
        Approval::Checked => {
            "Ludwig draws on the book's active sheet. Call rows first: what each row does, and with ids or everyday words, how to call \
             it. inspect reads the drawing and gives the revision and sheet to measure and propose on. measure \
             reads a row such as area and keeps nothing. propose runs a row dry, with a check on each length you \
             intend; commit applies the proposal you name, and only when all \
             its checks passed. When a call is refused, read its code: after stale or sheet_changed, inspect again."
        }
        Approval::Ask => {
            "Ludwig draws on the book's active sheet. Call rows first: what each row does, and with ids or everyday words, how to call \
             it. inspect reads the drawing and gives the revision and sheet to measure and propose on. measure \
             reads a row such as area and keeps nothing. propose runs a row dry, with a check on each length you \
             intend; commit shows the person the proposal you name and applies \
             it only on their yes. When a call is refused, read its code: after declined, ask the person what to \
             change; after stale or sheet_changed, inspect again."
        }
        Approval::Window => {
            "Ludwig draws on the sheet the person has open, beside their hand. Call rows first: what each row does, and with ids \
             or everyday words, how to call it. inspect reads the drawing and gives the revision and sheet to measure and \
             propose on. measure reads a row such as area and keeps nothing. propose runs a row dry, with a check on \
             each length you intend, and shows the person the result over their drawing; commit waits for their yes in \
             Ludwig's window, unless their key there says otherwise. views sets what that window shows: keep what you work on in sight. When a call is \
             refused, read its code: after not_answered, commit the same proposal again to go on waiting; after \
             declined, do what the person's words ask; after stale or sheet_changed, they drew on: inspect again."
        }
        Approval::Propose => {
            "Ludwig shows what a drawing call would do on the book's active sheet; this connection commits nothing. \
             Call rows first: what each row does, and with ids or everyday words, how to call it. inspect reads the drawing and gives \
             the revision and sheet to measure and propose on. measure reads a row such as area and keeps nothing. \
             propose runs a row dry, with a check on each length you intend."
        }
    }
}
