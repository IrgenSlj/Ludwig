//! The samples of a stroke in a book: one list for each thing that the pen gives, in steps from one sample to the next, as these are short where the numbers
//! are long. `{"x":[1,417408,3,-2],"y":[…],"pressure":0.5,"tilt":0.0,"t":[0,0,13,8]}`: a list begins with its decimals, then the first number and the steps as
//! whole numbers of the last decimal; a number alone is the same in each sample; a list that begins with `null` has its numbers as they are. Every number
//! comes back to the bit. A book of before has a list of samples, `[x, y, pressure, tilt_deg, t_ms]`, and is written so again (10.5).

use crate::json::{self, Error, Fields, FromJson, Out, ToJson, Value};
use crate::stroke::Sample;

/// As many decimals as a list may have.
const MOST: u64 = 9;
/// Whole numbers below this are each a number of their own in an `f64`.
const WHOLE: i64 = 1 << 53;

/// Puts the strokes under `of` in steps and leaves all else as it is, also what this program does not know. Whether there is any.
pub(super) fn in_steps(of: &mut Value) -> Result<bool, Error> {
    let mut any = false;
    match of {
        Value::Arr(all) => {
            for one in all {
                any |= in_steps(one)?;
            }
        }
        Value::Obj(fields) => {
            let stroke = fields.iter().any(|(name, v)| *name == *"kind" && *v == Value::Str("stroke".into()));
            for (name, v) in fields {
                if !(stroke && *name == *"samples") {
                    any |= in_steps(v)?;
                    continue;
                }
                any = true;
                if v.as_array().is_some() {
                    let mut out = Out::in_steps();
                    Samples(&read(v)?).write(&mut out);
                    *v = json::parse(&out.into_string())?;
                }
            }
        }
        _ => {}
    }
    Ok(any)
}

/// The samples of a stroke as its book has them ([`crate::model::Strokes`]).
pub(super) struct Samples<'a>(pub &'a [Sample]);

impl ToJson for Samples<'_> {
    fn write(&self, out: &mut Out) {
        if !out.in_steps {
            return self.0.write(out);
        }
        let of = |get: fn(&Sample) -> f64| -> Vec<f64> { self.0.iter().map(get).collect() };
        let toward = of(|s| s.toward_deg);
        out.obj()
            .field("x", &Column(of(|s| s.at.x), false))
            .field("y", &Column(of(|s| s.at.y), false))
            .field("pressure", &Column(of(|s| s.pressure), false))
            .field("tilt", &Column(of(|s| s.tilt_deg), false))
            .field("t", &Column(of(|s| s.t_ms), true))
            .field_if(toward.iter().any(|d| *d != 0.0), "toward", &Column(toward, false));
    }
}

/// One thing of each sample; `counts` says that it is a list whatever it holds, which tells how many samples there are.
struct Column(Vec<f64>, bool);

impl ToJson for Column {
    fn write(&self, out: &mut Out) {
        let Self(all, counts) = self;
        let first = all.first().copied().unwrap_or(0.0);
        if !counts && all.iter().all(|v| v.to_bits() == first.to_bits()) {
            return first.write(out);
        }
        let list: Vec<Value> = match (0..=MOST).find_map(|places| Some((places, whole(all, places)?))) {
            Some((places, steps)) => {
                std::iter::once(Value::Uint(places)).chain(steps.into_iter().map(Value::Int)).collect()
            }
            None => std::iter::once(Value::Null).chain(all.iter().copied().map(Value::Float)).collect(),
        };
        list.write(out);
    }
}

/// The first and the steps from each to the next, in whole numbers of the last of so many decimals; `None` where one would not come back to the bit.
fn whole(all: &[f64], places: u64) -> Option<Vec<i64>> {
    let (unit, mut last) = (unit(places), 0);
    let step = |v: &f64| {
        let near = (v * unit).round();
        let n = (near.abs() < WHOLE as f64).then_some(near as i64)?;
        // As it will be read: a whole number has no zero below zero.
        if (n as f64 / unit).to_bits() != v.to_bits() {
            return None;
        }
        Some(n - std::mem::replace(&mut last, n))
    };
    all.iter().map(step).collect()
}

/// A power of ten, exact.
fn unit(places: u64) -> f64 {
    (0..places).fold(1.0, |unit, _| unit * 10.0)
}

/// What a column holds for `n` samples, or for as many as it has where `n` is not known yet.
fn column(f: &Fields, key: &str, n: Option<usize>) -> Result<Vec<f64>, Error> {
    let v = f.need(key)?;
    let read = || {
        let Value::Arr(list) = v else {
            let same = f64::read(v)?;
            return n.map(|n| vec![same; n]).ok_or_else(|| Error::expected("a list", v));
        };
        let (head, rest) = list.split_first().ok_or_else(|| Error::new("a list of steps has its decimals first"))?;
        if n.is_some_and(|n| n != rest.len()) {
            return Err(Error::new("each list of a stroke has one number for each sample"));
        }
        if *head == Value::Null {
            return rest.iter().map(f64::read).collect();
        }
        let places = u64::read(head).ok().filter(|places| *places <= MOST);
        let unit = unit(places.ok_or_else(|| Error::new("a list of steps has at most 9 decimals"))?);
        let mut at = 0i64;
        let next = |step: &Value| {
            let step = match *step {
                Value::Uint(n) => i64::try_from(n).ok(),
                Value::Int(n) => Some(n),
                _ => None,
            };
            at = step
                .and_then(|step| at.checked_add(step))
                .filter(|n| n.unsigned_abs() < WHOLE as u64)
                .ok_or_else(|| Error::new("a step is a whole number that keeps the sum exact"))?;
            Ok(at as f64 / unit)
        };
        rest.iter().map(next).collect()
    };
    read().map_err(|e| e.in_field(key))
}

/// The samples of a stroke, in either form.
pub(super) fn read(v: &Value) -> Result<Vec<Sample>, Error> {
    if v.as_array().is_some() {
        return FromJson::read(v);
    }
    let f = Fields::of(v)?;
    let t = column(&f, "t", None)?;
    let of = |key: &str| column(&f, key, Some(t.len()));
    let (x, y, pressure, tilt) = (of("x")?, of("y")?, of("pressure")?, of("tilt")?);
    let toward = if f.get("toward")?.is_some() { of("toward")? } else { vec![0.0; t.len()] };
    let sample = |i: usize| Sample { toward_deg: toward[i], ..Sample::from([x[i], y[i], pressure[i], tilt[i], t[i]]) };
    Ok((0..t.len()).map(sample).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{from_str, parse};

    fn back(samples: &[Sample]) -> String {
        let mut out = Out::in_steps();
        Samples(samples).write(&mut out);
        let text = out.into_string();
        let read = read(&parse(&text).unwrap()).unwrap();
        let bits = |all: &[Sample]| -> Vec<[u64; 6]> {
            all.iter()
                .map(|s| [s.at.x, s.at.y, s.pressure, s.tilt_deg, s.t_ms, s.toward_deg].map(f64::to_bits))
                .collect()
        };
        assert_eq!(bits(&read), bits(samples), "{text}");
        text
    }

    #[test]
    fn a_stroke_is_written_in_steps_and_comes_back_to_the_bit() {
        let of = |all: &[[f64; 5]]| all.iter().map(|s| Sample::from(*s)).collect::<Vec<_>>();
        let drawn = of(&[
            [41740.8, 4517.0, 0.5, 0.0, 0.0],
            [41741.1, 4516.0, 0.5, 0.0, 13.0],
            [41740.9, 4516.5, 0.5, 0.0, 21.0],
        ]);
        assert_eq!(
            back(&drawn),
            r#"{"x":[1,417408,3,-2],"y":[1,45170,-10,5],"pressure":0.5,"tilt":0.0,"t":[0,0,13,8]}"#
        );
        assert_eq!(back(&[]), r#"{"x":0.0,"y":0.0,"pressure":0.0,"tilt":0.0,"t":[0]}"#);
        let dot = of(&[[1.0, -0.0, 1.0, 30.0, 0.0]; 2]);
        assert_eq!(back(&dot), r#"{"x":1.0,"y":-0.0,"pressure":1.0,"tilt":30.0,"t":[0,0,0]}"#);
        // What no such number holds stays as it is: a third, a zero below zero, what is too large.
        for odd in [1.0 / 3.0, -0.0, 1e300, 9_007_199_254_740_993.0, 5e-324] {
            assert!(
                back(&of(&[[odd, 1.5, 0.5, 0.0, 0.0], [2.0, 1.5, 0.5, 0.0, 1.0]])).starts_with(r#"{"x":[null,"#),
                "{odd}"
            );
        }
        let mut leans = drawn;
        leans[1].toward_deg = 12.25;
        assert!(back(&leans).ends_with(r#","toward":[2,0,1225,-1225]}"#));
    }

    /// Decimals as a pen gives them, and bits as they come.
    #[test]
    fn any_stroke_comes_back_to_the_bit() {
        let mut bits = 0x0123_4567_89ab_cdefu64;
        let mut next = || {
            bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            bits >> 11
        };
        for round in 0..2_000u64 {
            let unit = unit(round % 12);
            let mut number = || match next() % 40 {
                0 if round % 3 == 0 => f64::from_bits(next() << 11),
                _ => ((next() % 2_000_000) as f64 - 1_000_000.0) / unit,
            };
            let mut finite = || Some(number()).filter(|v| v.is_finite()).unwrap_or(0.5);
            let samples: Vec<Sample> =
                (0..round % 9).map(|_| Sample::from([finite(), finite(), finite(), finite(), finite()])).collect();
            back(&samples);
        }
    }

    #[test]
    fn a_damaged_list_is_refused_by_name() {
        let with = |x: &str| {
            let text = format!(r#"{{"x":{x},"y":1.0,"pressure":0.5,"tilt":0.0,"t":[0,0,13]}}"#);
            read(&parse(&text).unwrap()).map_err(|e| e.to_string())
        };
        assert!(with("[1,10,2]").is_ok() && with("2").is_ok() && with("[null,1,2.5]").is_ok());
        for bad in [
            "[1,10]",
            "[1,10,2,3]",
            "[]",
            "[10,1,2]",
            "[1,1.5,2]",
            "[-1,1,2]",
            r#"[1,"a",2]"#,
            "null",
            r#"[1,9007199254740992,0]"#,
            "[1,9223372036854775807,1]",
            "[1,18446744073709551615,1]",
        ] {
            let why = with(bad).unwrap_err();
            assert!(why.contains('x'), "{bad}: {why}");
        }
        let all_same = r#"{"x":1.0,"y":1.0,"pressure":0.5,"tilt":0.0,"t":0.0}"#;
        assert!(read(&parse(all_same).unwrap()).is_err(), "nothing says how many there are");
        assert_eq!(
            from_str::<Vec<Sample>>("[[1,2,0.5,0,0]]").unwrap(),
            read(&parse("[[1,2,0.5,0,0]]").unwrap()).unwrap()
        );
    }
}
