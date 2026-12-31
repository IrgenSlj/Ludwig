//! The base maths' values as JSON: points and vectors as `[x, y]` or `[x, y, z]`, a direction as its unit vector.

use super::{Error, FromJson, Out, ToJson, Value};
use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};

macro_rules! pair {
    ($($T:ident),+) => {$(
        impl ToJson for $T {
            fn write(&self, out: &mut Out) {
                [self.x, self.y].write(out);
            }
        }
        impl FromJson for $T {
            fn read(v: &Value) -> Result<Self, Error> {
                <[f64; 2]>::read(v).map(|[x, y]| $T::new(x, y))
            }
        }
    )+};
}

macro_rules! triple {
    ($($T:ident),+) => {$(
        impl ToJson for $T {
            fn write(&self, out: &mut Out) {
                [self.x, self.y, self.z].write(out);
            }
        }
        impl FromJson for $T {
            fn read(v: &Value) -> Result<Self, Error> {
                <[f64; 3]>::read(v).map(|[x, y, z]| $T::new(x, y, z))
            }
        }
    )+};
}

pair!(Point2, Vec2);
triple!(Point3, Vec3);

impl ToJson for Dir2 {
    fn write(&self, out: &mut Out) {
        self.vec().write(out);
    }
}

/// A stored direction is brought back to unit length; a zero or non-finite one is refused.
impl FromJson for Dir2 {
    fn read(v: &Value) -> Result<Self, Error> {
        Dir2::new(Vec2::read(v)?).ok_or_else(|| Error::new("expected a direction, found a zero vector"))
    }
}

/// A length rounded to a tenth, to be read and not drawn from. A whole one is written without its point: a list has many.
pub struct Short(pub f64);

impl ToJson for Short {
    fn write(&self, out: &mut Out) {
        let tenths = (self.0 * 10.0).round();
        if tenths % 10.0 == 0.0 { out.int((tenths / 10.0) as i64) } else { (tenths / 10.0).write(out) }
    }
}
