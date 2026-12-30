//! What the page is told of a scene that goes along (4.5): how long it takes, how far it goes and what it goes through.

use ludwig_book::json::{self, Out, ToJson};
use ludwig_engine::walk::{Met, Way};

use crate::camera::left;
use crate::host::Host;

/// `{"seconds", "far", "meets": [{"name", "far"}]}`, the lengths in mm along the way.
struct Told<'a>(&'a Host, Way, Vec<Met>);

/// A solid it goes through, by its name.
struct One<'a>(&'a str, f64);

impl ToJson for One<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.0).field("far", &self.1);
    }
}

impl ToJson for Told<'_> {
    fn write(&self, out: &mut Out) {
        let Self(host, way, met) = self;
        let met: Vec<One> = met.iter().map(|m| One(host.called(&m.part), m.far)).collect();
        out.obj().field("seconds", &way.seconds()).field("far", &way.far()).field("meets", &met);
    }
}

impl Host {
    /// Of the kept view at a place in the report's list, as JSON ([`Told`]); `null` where it stands still, and `{}` where what it
    /// goes along is gone. The layers it leaves out are not in its way.
    pub fn walk(&self, i: usize) -> String {
        let (book, solids) = (&self.book, &self.solids);
        let Some(eye) = book.live_eyes().nth(i).filter(|eye| eye.def.walk.is_some()) else { return "null".into() };
        let Some(way) = Way::of(book, &eye.def) else { return "{}".into() };
        let met = if eye.def.without.is_empty() {
            way.meets(solids.parts())
        } else {
            way.meets(&left(book, solids, |id| &book.parts[self.positions[id]], &eye.def.without))
        };
        json::to_string(&Told(self, way, met))
    }
}
