//! Where a part stands: once, or many times over. Each of its places has a number of its own, which it keeps when others are
//! taken away and which none is given again: what is drawn, measured or said of a place still finds that one.

use crate::about::About;
use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::off::Mark;
use crate::{Point3, Vec3};

/// The number a place keeps, from 0, in the order the places of its part were made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaceId(pub u32);

impl ToJson for PlaceId {
    fn write(&self, out: &mut Out) {
        out.uint(self.0.into());
    }
}

impl FromJson for PlaceId {
    fn read(v: &Value) -> Result<Self, Error> {
        u32::read(v).map(Self)
    }
}

/// A part's position and orientation. The plane stays right-handed. A reflection reverses
/// the part's own x axis before placement, leaving its depth in the same direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub frame: Frame,
    pub mirrored: bool,
}

impl From<&Frame> for Pose {
    fn from(frame: &Frame) -> Self {
        Self { frame: *frame, mirrored: false }
    }
}

impl Pose {
    /// Origin and the part's three axes in world coordinates, including its handedness.
    pub fn axes(self) -> Option<(Point3, Vec3, Vec3, Vec3)> {
        let Frame::Plane { origin, u, v } = self.frame else { return None };
        Some((origin, if self.mirrored { -u } else { u }, v, u.cross(v)))
    }

    /// The same way round with its origin at `to`. `None` where it has no plane.
    pub fn at(self, to: Point3) -> Option<Self> {
        let Frame::Plane { u, v, .. } = self.frame else { return None };
        Some(Self { frame: Frame::Plane { origin: to, u, v }, ..self })
    }

    /// Where this stands relative to `was`, carried to `now`. A translation alone stays exact.
    pub fn carried(self, was: Self, now: Self) -> Option<Self> {
        let (origin, u, v, _) = self.axes()?;
        let (from, x, y, z) = was.axes()?;
        let (to, a, b, c) = now.axes()?;
        if (x, y, z) == (a, b, c) {
            let Frame::Plane { u, v, .. } = self.frame else { return None };
            return Some(Self { frame: Frame::Plane { origin: origin + (to - from), u, v }, ..self });
        }
        let turn = |w: Vec3| a * w.dot(x) + b * w.dot(y) + c * w.dot(z);
        let mirrored = self.mirrored ^ was.mirrored ^ now.mirrored;
        let u = if mirrored { -turn(u) } else { turn(u) };
        Some(Self { frame: Frame::Plane { origin: to + turn(origin - from), u, v: turn(v) }, mirrored })
    }
}

/// One of a part's places.
#[derive(Clone, Debug, PartialEq)]
pub struct PartPlace {
    pub id: PlaceId,
    pub pose: Pose,
    /// What is said of this one alone; its part says the rest.
    pub about: About,
    /// Whether the part is hidden or locked there, whatever its layer says ([`crate::off`]).
    pub mark: Mark,
}

/// The plane is still available to readers that need only its origin or normal.
impl std::ops::Deref for PartPlace {
    type Target = Pose;

    fn deref(&self) -> &Pose {
        &self.pose
    }
}

/// The places of a part, in the order they are painted and counted. No two have one number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    all: Vec<PartPlace>,
    /// The number the next one gets: over every number that was ever given.
    next: u32,
}

impl Places {
    /// Stands the part once more.
    pub fn add(&mut self, frame: Frame) -> PlaceId {
        self.put(Pose::from(&frame))
    }

    /// Another place of the same part, reflected in its own upright line.
    pub fn add_mirrored(&mut self, frame: Frame) -> PlaceId {
        self.put(Pose { frame, mirrored: true })
    }

    pub fn put(&mut self, pose: Pose) -> PlaceId {
        let id = PlaceId(self.next);
        self.next = self.next.saturating_add(1);
        self.all.push(PartPlace { id, pose, about: About::default(), mark: Mark::default() });
        id
    }

    /// Stands the part once more as it is at the place `of`, on another plane. What was that one's alone, such as its number, is
    /// not said of the new one.
    pub fn again(&mut self, of: PlaceId, frame: Frame) -> Option<PlaceId> {
        self.copy_at(of, Pose { frame, ..self.find(of)?.pose })
    }

    pub fn copy_at(&mut self, of: PlaceId, pose: Pose) -> Option<PlaceId> {
        let of = self.find(of)?.clone();
        Some(self.copy_of(&of, pose))
    }

    fn copy_of(&mut self, of: &PartPlace, pose: Pose) -> PlaceId {
        let id = self.put(pose);
        self.all.last_mut().expect("it was just put there").about = of.about.clone().of_a_copy();
        id
    }

    /// Takes a place away. The others keep their numbers.
    pub fn take(&mut self, id: PlaceId) -> Option<PartPlace> {
        let at = self.all.iter().position(|s| s.id == id)?;
        Some(self.all.remove(at))
    }

    /// Stands every place elsewhere; each keeps its number and what is said of it. `None` where one cannot stand there.
    pub fn carried(&self, by: impl Fn(&PartPlace) -> Option<Frame>) -> Option<Self> {
        self.mapped(|p| Some(Pose { frame: by(p)?, ..p.pose }))
    }

    /// A motion that may change the hand of each place.
    pub fn mapped(&self, by: impl Fn(&PartPlace) -> Option<Pose>) -> Option<Self> {
        let carry = |p: &PartPlace| Some(PartPlace { pose: by(p)?, ..p.clone() });
        Some(Self { all: self.all.iter().map(carry).collect::<Option<_>>()?, next: self.next })
    }

    /// Stands the part with its origin at each of `all` and nowhere else. A place that is where one of them was stays as it is; the
    /// others go, in their order, to where none is yet, turned as they are. What is left over is taken away, and a place more
    /// stands as the first one does, under a new number. `None` where one has no plane.
    pub fn stood(&self, all: &[Point3]) -> Option<Self> {
        let like = self.all.first()?;
        let mut left = self.all.clone();
        let is_there = |p: &PartPlace, to: Point3| matches!(p.frame, Frame::Plane { origin, .. } if origin == to);
        let mut stay = |to: &Point3| left.iter().position(|p| is_there(p, *to)).map(|i| left.remove(i));
        let stay: Vec<_> = all.iter().map(&mut stay).collect();
        let (mut left, mut out) = (left.into_iter(), Self { all: Vec::with_capacity(all.len()), next: self.next });
        for (&to, place) in all.iter().zip(stay) {
            let Some(place) = place.or_else(|| left.next()) else {
                out.copy_of(like, like.pose.at(to)?);
                continue;
            };
            out.all.push(PartPlace { pose: place.pose.at(to)?, ..place });
        }
        Some(out)
    }

    /// The same by whole places: each is turned as it says too.
    pub fn posed(&self, all: &[Pose]) -> Option<Self> {
        let at: Option<Vec<Point3>> = all.iter().map(|pose| pose.axes().map(|(at, ..)| at)).collect();
        let mut out = self.stood(&at?)?;
        out.all.iter_mut().zip(all).for_each(|(place, pose)| place.pose = *pose);
        Some(out)
    }

    /// The same places for a copy, none with a number of its own.
    pub fn of_a_copy(mut self) -> Self {
        for place in &mut self.all {
            place.about = place.about.of_a_copy();
            place.mark = Mark::default();
        }
        self
    }

    pub fn find(&self, id: PlaceId) -> Option<&PartPlace> {
        self.all.iter().find(|s| s.id == id)
    }

    /// What one of them says of its own, to change it.
    pub fn about(&mut self, id: PlaceId) -> Option<&mut About> {
        self.all.iter_mut().find(|s| s.id == id).map(|s| &mut s.about)
    }

    /// Hides or locks the part at some of its places, and shows or frees it there.
    pub fn mark(&mut self, marks: impl IntoIterator<Item = (PlaceId, Mark)>) {
        for (id, mark) in marks {
            if let Some(place) = self.all.iter_mut().find(|s| s.id == id) {
                place.mark = mark;
            }
        }
    }

    /// Whether the same places lie on the same planes, whatever is said of them.
    pub fn lie_as(&self, was: &Self) -> bool {
        let same = |(a, b): (&PartPlace, &PartPlace)| (a.id, a.pose) == (b.id, b.pose);
        self.len() == was.len() && self.iter().zip(was.iter()).all(same)
    }

    /// The number the next one gets, when the places that are there do not tell it.
    pub(crate) fn next(&self) -> Option<u32> {
        (self.next != over(&self.all)).then_some(self.next)
    }

    /// The places a file has, and the number it says the next one gets.
    pub(crate) fn read(all: &Value, next: Option<u32>) -> Result<Self, Error> {
        let rows = all.as_array().ok_or_else(|| Error::expected("a list", all))?;
        let mut places = Self::default();
        for (i, row) in rows.iter().enumerate() {
            let stand = || {
                // A place that says no number has that of its order, as in every book before 2026-12-24.
                let fields = Fields::of(row)?;
                let id = fields.opt("id")?.unwrap_or(PlaceId(i as u32));
                if places.find(id).is_some() || id.0 == u32::MAX {
                    return Err(Error::new("each place of a part has a number of its own").in_field("id"));
                }
                let pose = Pose { frame: Frame::read(row)?, mirrored: fields.or("mirrored", false)? };
                Ok(PartPlace { id, pose, about: About::read(&fields)?, mark: Mark::of(&fields)? })
            };
            let stand = stand().map_err(|e| e.in_element(i))?;
            places.all.push(stand);
        }
        places.next = over(&places.all).max(next.unwrap_or(0));
        Ok(places)
    }
}

/// The least number above all that are there.
fn over(all: &[PartPlace]) -> u32 {
    all.iter().map(|s| s.id.0 + 1).max().unwrap_or(0)
}

impl std::ops::Deref for Places {
    type Target = [PartPlace];

    fn deref(&self) -> &[PartPlace] {
        &self.all
    }
}

impl FromIterator<Frame> for Places {
    fn from_iter<I: IntoIterator<Item = Frame>>(frames: I) -> Self {
        let mut places = Self::default();
        for frame in frames {
            places.add(frame);
        }
        places
    }
}

impl From<Vec<Frame>> for Places {
    fn from(frames: Vec<Frame>) -> Self {
        frames.into_iter().collect()
    }
}

/// A list of planes, each with its `"id"` where that is not its place in the list, and what it says of its own.
impl ToJson for Places {
    fn write(&self, out: &mut Out) {
        struct Row<'a>(usize, &'a PartPlace);
        impl ToJson for Row<'_> {
            fn write(&self, out: &mut Out) {
                let Row(i, stand) = self;
                let mut o = out.obj();
                o.field_if(stand.id.0 as usize != *i, "id", &stand.id);
                stand.pose.frame.fields(&mut o);
                o.field_if(stand.pose.mirrored, "mirrored", &true);
                stand.about.fields(&mut o);
                stand.mark.fields(&mut o);
            }
        }
        out.list(&self.all.iter().enumerate().map(|(i, s)| Row(i, s)).collect::<Vec<_>>());
    }
}
