//! The forms of standard types: booleans, numbers, strings, lists, fixed arrays, options and boxes.
//!
//! A float field takes any number; an integer field takes only an integer in its range, never `1.5` or `1e3`.

use super::{Error, FromJson, Out, ToJson, Value};

impl ToJson for bool {
    fn write(&self, out: &mut Out) {
        out.bool(*self);
    }
}

impl ToJson for f64 {
    fn write(&self, out: &mut Out) {
        out.float(*self);
    }
}

impl ToJson for u32 {
    fn write(&self, out: &mut Out) {
        out.uint(u64::from(*self));
    }
}

impl ToJson for u64 {
    fn write(&self, out: &mut Out) {
        out.uint(*self);
    }
}

impl ToJson for usize {
    fn write(&self, out: &mut Out) {
        out.uint(*self as u64);
    }
}

impl ToJson for i32 {
    fn write(&self, out: &mut Out) {
        out.int(i64::from(*self));
    }
}

impl ToJson for str {
    fn write(&self, out: &mut Out) {
        out.str(self);
    }
}

impl ToJson for String {
    fn write(&self, out: &mut Out) {
        out.str(self);
    }
}

impl<T: ToJson + ?Sized> ToJson for &T {
    fn write(&self, out: &mut Out) {
        (**self).write(out);
    }
}

impl<T: ToJson + ?Sized> ToJson for Box<T> {
    fn write(&self, out: &mut Out) {
        (**self).write(out);
    }
}

impl<T: ToJson> ToJson for [T] {
    fn write(&self, out: &mut Out) {
        out.list(self);
    }
}

impl<T: ToJson, const N: usize> ToJson for [T; N] {
    fn write(&self, out: &mut Out) {
        out.list(self);
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn write(&self, out: &mut Out) {
        out.list(self);
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn write(&self, out: &mut Out) {
        match self {
            Some(v) => v.write(out),
            None => out.null(),
        }
    }
}

/// Kept whole, so every field in it counts as read.
impl FromJson for Value {
    fn read(v: &Value) -> Result<Self, Error> {
        v.read_whole();
        Ok(v.clone())
    }
}

impl ToJson for Value {
    fn write(&self, out: &mut Out) {
        match self {
            Value::Null => out.null(),
            Value::Bool(b) => out.bool(*b),
            Value::Uint(n) => out.uint(*n),
            Value::Int(n) => out.int(*n),
            Value::Float(x) => out.float(*x),
            Value::Str(text) => out.str(text),
            Value::Arr(all) => out.list(all),
            Value::Obj(fields) => {
                let mut o = out.obj();
                fields.iter().for_each(|(key, v)| {
                    o.field(key, v);
                });
            }
        }
    }
}

impl FromJson for bool {
    fn read(v: &Value) -> Result<Self, Error> {
        match v {
            Value::Bool(b) => Ok(*b),
            _ => Err(Error::expected("a boolean", v)),
        }
    }
}

impl FromJson for f64 {
    fn read(v: &Value) -> Result<Self, Error> {
        match *v {
            Value::Uint(u) => Ok(u as f64),
            Value::Int(i) => Ok(i as f64),
            Value::Float(x) => Ok(x),
            _ => Err(Error::expected("a number", v)),
        }
    }
}

/// An integer in the range of `T`.
fn integer<T: TryFrom<u64> + TryFrom<i64>>(v: &Value) -> Result<T, Error> {
    let fits = match *v {
        Value::Uint(u) => T::try_from(u).ok(),
        Value::Int(i) => T::try_from(i).ok(),
        _ => return Err(Error::expected("an integer", v)),
    };
    fits.ok_or_else(|| Error::new("integer out of range"))
}

impl FromJson for u32 {
    fn read(v: &Value) -> Result<Self, Error> {
        integer(v)
    }
}

impl FromJson for u64 {
    fn read(v: &Value) -> Result<Self, Error> {
        integer(v)
    }
}

impl FromJson for i32 {
    fn read(v: &Value) -> Result<Self, Error> {
        integer(v)
    }
}

impl FromJson for String {
    fn read(v: &Value) -> Result<Self, Error> {
        v.as_str().map(str::to_owned).ok_or_else(|| Error::expected("a string", v))
    }
}

impl<T: FromJson> FromJson for Box<T> {
    fn read(v: &Value) -> Result<Self, Error> {
        T::read(v).map(Box::new)
    }
}

/// `null` is `None`.
impl<T: FromJson> FromJson for Option<T> {
    fn read(v: &Value) -> Result<Self, Error> {
        match v {
            Value::Null => Ok(None),
            _ => T::read(v).map(Some),
        }
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    fn read(v: &Value) -> Result<Self, Error> {
        let Some(items) = v.as_array() else { return Err(Error::expected("an array", v)) };
        // A plain loop: a chain that collects is 4 KB more of the page, over all the types read.
        let mut out = Vec::with_capacity(items.len());
        for (i, x) in items.iter().enumerate() {
            match T::read(x) {
                Ok(x) => out.push(x),
                Err(e) => return Err(e.in_element(i)),
            }
        }
        Ok(out)
    }
}

/// Exactly `N` numbers.
impl<T: FromJson + Copy + Default, const N: usize> FromJson for [T; N] {
    fn read(v: &Value) -> Result<Self, Error> {
        let items = v.as_array().ok_or_else(|| Error::expected("an array", v))?;
        if items.len() != N {
            return Err(Error::new(format!("expected {N} numbers, found {}", items.len())));
        }
        let mut out = [T::default(); N];
        for (i, (o, x)) in out.iter_mut().zip(items).enumerate() {
            *o = T::read(x).map_err(|e| e.in_element(i))?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::from_str;

    #[test]
    fn integers_refuse_fractions_and_what_does_not_fit() {
        assert_eq!(from_str::<u32>("4294967295"), Ok(u32::MAX));
        assert!(from_str::<u32>("4294967296").is_err());
        assert!(from_str::<u32>("-1").is_err());
        assert!(from_str::<u32>("1.0").is_err());
        assert_eq!(from_str::<i32>("-2147483648"), Ok(i32::MIN));
        assert_eq!(from_str::<f64>("3"), Ok(3.0));
        assert_eq!(from_str::<Option<f64>>("null"), Ok(None));
        assert_eq!(from_str::<[f64; 2]>("[1,2.5]"), Ok([1.0, 2.5]));
        assert_eq!(from_str::<[f64; 2]>("[1]").unwrap_err().to_string(), "expected 2 numbers, found 1");
        assert_eq!(
            from_str::<Vec<u32>>("[1,\"a\"]").unwrap_err().to_string(),
            "[1]: expected an integer, found a string"
        );
    }
}
