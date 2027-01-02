//! Ludwig's own file for the page ([`ludwig_book::file::message`]).

use crate::Written;
use ludwig_book::file::message;
pub use ludwig_book::file::message::open;

/// The file of a message, and in words what of it is left out.
pub fn save(message: &[u8]) -> Result<Written, String> {
    message::save(message).map(|(bytes, told)| Written { bytes, told })
}
