//! The display settings (`ludwig_ops::display`) as the pad stores them among its settings and sends them in its
//! chrome. A choice is stored by the id the shared record gives it, and an absent field reads as its default; the
//! reader of the record (a stored setting, a command) decides what a value out of range means.

use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value, read_name};
use ludwig_ops::display::{Bar, BarLength, Contrast, Display, Hand, Look, Motion, Rest, Scale, Shown};

/// A part of the shared record in its JSON form. The record belongs to `ludwig_ops` and the form to the document, so
/// the pad, which knows both, joins them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stored<T>(pub T);

/// A choice of the shared record, read and written by its own ids.
macro_rules! by_id {
    ($($ty:ty),+) => {$(
        impl ToJson for Stored<$ty> {
            fn write(&self, out: &mut Out) {
                out.str(self.0.id());
            }
        }

        impl FromJson for Stored<$ty> {
            fn read(v: &Value) -> Result<Self, Error> {
                Ok(Self(<$ty>::ALL[read_name(v, <$ty>::IDS)?]))
            }
        }
    )+};
}

by_id!(Look, Motion, Contrast, Bar, BarLength);

/// A record whose fields are written by name; an absent one reads as the record's default. A field after the bar is
/// itself a part of the shared record.
macro_rules! record {
    ($ty:ident { $($plain:ident),* | $($part:ident),* }) => {
        impl ToJson for Stored<$ty> {
            fn write(&self, out: &mut Out) {
                let mut o = out.obj();
                $(o.field(stringify!($part), &Stored(self.0.$part));)*
                $(o.field(stringify!($plain), &self.0.$plain);)*
            }
        }

        impl FromJson for Stored<$ty> {
            fn read(v: &Value) -> Result<Self, Error> {
                let f = Fields::of(v)?;
                let d = $ty::default();
                Ok(Self($ty {
                    $($part: f.or(stringify!($part), Stored(d.$part))?.0,)*
                    $($plain: f.or(stringify!($plain), d.$plain)?,)*
                }))
            }
        }
    };
}

record!(Display { | look, scale, rest, motion, contrast, shown, hand });
record!(Scale { all, file, tools, values, foot | });
record!(Shown { letters, plotted, speed | bar, bar_length });
record!(Hand { turn | });
record!(Rest { idle_s, group_s, plain_s, near | });

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_book::json;

    #[test]
    fn the_record_reads_back_and_a_stored_value_out_of_range_takes_its_default() {
        let mut d = Display { look: Look::Mono, motion: Motion::Reduced, ..Display::default() };
        d.scale.values = 1.25;
        d.rest.idle_s = 0.0;
        assert_eq!(json::from_str(&json::to_string(&Stored(d))), Ok(Stored(d)));
        let odd = r#"{"look":"mono","scale":{"all":9},"rest":{"near":0.5}}"#;
        let read = json::from_str::<Stored<Display>>(odd).unwrap().0.valid();
        assert_eq!((read.look, read.scale.all, read.rest.near, read.rest.idle_s), (Look::Mono, 1.0, 0.5, 20.0));
        assert!(json::from_str::<Stored<Display>>(r#"{"look":"grey"}"#).is_err(), "an unknown choice is named");
    }
}
