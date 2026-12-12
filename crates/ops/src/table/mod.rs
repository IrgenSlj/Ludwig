//! Every command, one row each, in three sections: [`shared`] (both programs host it, or will), [`ludwig`] and
//! [`pad`] (one program only). A row is a named static, so a host binds the rows it runs and links nothing else:
//! the pad's wasm carries no Ludwig-only row.
//!
//! A row hosted by both programs is one command: the host decides whether its result is a hand mark or an exact
//! entity. Rows with the same intent but a different gesture in each program are distinct rows that name each
//! other in `pair`.

pub mod ludwig;
pub mod pad;
pub mod shared;

use crate::spec::CommandSpec;

/// The sections, in display order.
pub const SECTIONS: [&[&CommandSpec]; 3] = [shared::ROWS, ludwig::ROWS, pad::ROWS];

/// Every row.
pub fn all() -> impl Iterator<Item = &'static CommandSpec> {
    SECTIONS.into_iter().flatten().copied()
}

/// The row with this id.
pub fn find(id: &str) -> Option<&'static CommandSpec> {
    all().find(|c| c.id == id)
}

/// The row with this alias, typed in any case.
pub fn by_alias(alias: &str) -> Option<&'static CommandSpec> {
    all().find(|c| !c.alias.is_empty() && c.alias.eq_ignore_ascii_case(alias))
}
