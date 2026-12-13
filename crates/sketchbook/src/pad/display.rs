//! The display settings (`ludwig_ops::display`) as the pad stores them among its settings and sends them in its
//! chrome. A choice is stored by the id the shared record gives it, and an absent field reads as its default; the
//! reader of the record (a stored setting, a command) decides what a value out of range means.

use crate::json::{Error, Fields, FromJson, Out, ToJson, Value, read_name};
use ludwig_ops::display::{Contrast, Display, Look, Motion, Rest, Scale};

/// A choice of the shared record, read and written by its own ids.
macro_rules! by_id {
    ($($ty:ty),+) => {$(
        impl ToJson for $ty {
            fn write(&self, out: &mut Out) {
                out.str(self.id());
            }
        }

        impl FromJson for $ty {
            fn read(v: &Value) -> Result<Self, Error> {
                Ok(<$ty>::ALL[read_name(v, <$ty>::IDS)?])
            }
        }
    )+};
}

by_id!(Look, Motion, Contrast);

impl ToJson for Display {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("look", &self.look)
            .field("scale", &self.scale)
            .field("rest", &self.rest)
            .field("motion", &self.motion)
            .field("contrast", &self.contrast);
    }
}

impl FromJson for Display {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let d = Display::default();
        Ok(Self {
            look: f.or("look", d.look)?,
            scale: f.or("scale", d.scale)?,
            rest: f.or("rest", d.rest)?,
            motion: f.or("motion", d.motion)?,
            contrast: f.or("contrast", d.contrast)?,
        })
    }
}

impl ToJson for Scale {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("all", &self.all)
            .field("file", &self.file)
            .field("tools", &self.tools)
            .field("values", &self.values)
            .field("foot", &self.foot);
    }
}

impl FromJson for Scale {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let d = Scale::default();
        Ok(Self {
            all: f.or("all", d.all)?,
            file: f.or("file", d.file)?,
            tools: f.or("tools", d.tools)?,
            values: f.or("values", d.values)?,
            foot: f.or("foot", d.foot)?,
        })
    }
}

impl ToJson for Rest {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("idle_s", &self.idle_s)
            .field("group_s", &self.group_s)
            .field("plain_s", &self.plain_s)
            .field("near", &self.near);
    }
}

impl FromJson for Rest {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let d = Rest::default();
        Ok(Self {
            idle_s: f.or("idle_s", d.idle_s)?,
            group_s: f.or("group_s", d.group_s)?,
            plain_s: f.or("plain_s", d.plain_s)?,
            near: f.or("near", d.near)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    #[test]
    fn the_record_reads_back_and_a_stored_value_out_of_range_takes_its_default() {
        let mut d = Display { look: Look::Mono, motion: Motion::Reduced, ..Display::default() };
        d.scale.values = 1.25;
        d.rest.idle_s = 0.0;
        assert_eq!(json::from_str::<Display>(&json::to_string(&d)), Ok(d));
        let odd = r#"{"look":"mono","scale":{"all":9},"rest":{"near":0.5}}"#;
        let read = json::from_str::<Display>(odd).unwrap().valid();
        assert_eq!((read.look, read.scale.all, read.rest.near, read.rest.idle_s), (Look::Mono, 1.0, 0.5, 10.0));
        assert!(json::from_str::<Display>(r#"{"look":"grey"}"#).is_err(), "an unknown choice is named");
    }
}
