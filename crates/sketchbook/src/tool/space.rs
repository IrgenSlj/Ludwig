//! What a tool shows in the model, for the 3D views (DS11). The page draws it as the signs of a drawing (`marks3d.js`): their sizes
//! and colours are its own.

use super::Goes;
use crate::{Point3, Vec3};
use ludwig_book::json::{Out, ToJson};
use ludwig_book::model::PartId;
use ludwig_book::places::PlaceId;

/// A straight piece in the model, mm.
pub type Edge = [Point3; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InSpace {
    /// The solids that go as they are, each by its part, its place and how far.
    pub went: Vec<(PartId, PlaceId, [f64; 3])>,
    /// They stay as well: what goes are copies.
    pub copies: bool,
    /// Points already chosen by the hand.
    pub picks: Vec<Point3>,
    /// The points of the line that is picked, where 3D shows them.
    pub points: Vec<Point3>,
    /// The edges of the others where they would be.
    pub edges: Vec<Edge>,
    /// The edges of what goes where it stands.
    pub was: Vec<Edge>,
    /// From the origin to where that goes.
    pub run: Option<Edge>,
    /// Whether how long that is says how far the things go.
    pub measured: bool,
    /// That it says how high something is: a finger that lifts has said it, where a destination waits for the confirm key.
    pub rises: bool,
    /// What the place is held to: its name, a point of the line and its way.
    pub held: Option<(&'static str, Point3, Vec3)>,
}

impl InSpace {
    /// The way from the first place to the next alone.
    pub fn along(run: Option<Edge>) -> Self {
        Self { run, measured: true, ..Self::default() }
    }
}

impl ToJson for InSpace {
    fn write(&self, out: &mut Out) {
        let point = |p: Point3| [p.x, p.y, p.z];
        let all = |edges: &[Edge]| -> Vec<_> { edges.iter().map(|e| e.map(point)).collect() };
        let went: Vec<_> = self.went.iter().map(|(part, place, by)| Goes { part, place: *place, by }).collect();
        let mut o = out.obj();
        o.field("went", &went)
            .field("copies", &self.copies)
            .field("edges", &all(&self.edges))
            .field("was", &all(&self.was));
        if !self.picks.is_empty() {
            o.field("picks", &self.picks);
        }
        o.field_if(!self.points.is_empty(), "points", &self.points);
        if let Some([from, to]) = self.run {
            o.field("run", &[from, to].map(point));
            o.field_if(self.measured, "far", &(to - from).length());
            o.field_if(!self.rises, "waits", &true);
        }
        if let Some((by, at, way)) = self.held {
            o.field("by", &by).field("at", &point(at)).field("way", &[way.x, way.y, way.z]);
        }
    }
}
