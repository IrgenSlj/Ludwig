//! Shared constructors for the book tests.

use ludwig_book::Point2;

pub fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}
