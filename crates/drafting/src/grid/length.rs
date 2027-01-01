//! How long the grid's lines are: clear of what is built, or as an older grid says it, past the last line they cross.

use ludwig_book::grid::look::Look;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_sketchbook::tool::catalogue::Field;

pub(super) const PAST: Field = (
    "run_past",
    r#"{"type":"number","minimum":0,"maximum":500,"description":"How far the grid's lines run past the last one they cross, at the end with the name, in mm on paper, whatever is built there; half of it at the other end. `run_clear` in its place keeps the names off the building."}"#,
);

pub(super) const CLEAR: Field = (
    "run_clear",
    r#"{"anyOf":[{"type":"number","minimum":0,"maximum":1000000},{"type":"array","items":{"type":"number","minimum":0,"maximum":1000000},"minItems":4,"maxItems":4},{"const":"auto"}],"description":"How far the grid's lines run clear of what is built, in mm in the model, so that no name stands under a roof or on a terrace: one number, or [left, right, below, above]. `auto`, as a new grid has it: 10 mm on paper."}"#,
);

/// What a call says of it; one way takes the place of the other.
#[derive(Clone, Copy)]
pub(super) enum Length {
    Past(f64),
    Clear(Clear),
}

impl Length {
    pub(super) fn read(f: &Fields) -> Result<Option<Self>, Error> {
        match (f.opt("run_past")?, f.opt("run_clear")?) {
            (Some(_), Some(_)) => Err(Error::new("give `run_past` or `run_clear`, not both")),
            (past, clear) => Ok(past.map(Self::Past).or(clear.map(Self::Clear))),
        }
    }

    pub(super) fn onto(self, look: &mut Look) {
        (look.past, look.clear) = match self {
            Self::Past(past) => (Some(past), None),
            Self::Clear(Clear(clear)) => (None, clear),
        };
    }
}

/// How far on the left, on the right, below and above; `None` is by itself.
#[derive(Clone, Copy)]
pub(super) struct Clear(Option<[f64; 4]>);

impl FromJson for Clear {
    fn read(v: &Value) -> Result<Self, Error> {
        if v.as_str() == Some("auto") {
            return Ok(Self(None));
        }
        let all = f64::read(v).map(|far| [far; 4]).or_else(|_| <[f64; 4]>::read(v));
        let why = "`run_clear` is a distance in mm, four of them (left, right, below, above), or `auto`";
        all.map(|all| Self(Some(all))).map_err(|_| Error::new(why))
    }
}
