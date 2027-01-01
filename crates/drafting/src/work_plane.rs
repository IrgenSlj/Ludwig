//! Work plane (V348): a new figure takes the plane picked and leaves the old drawing alone. Move drawing takes a plane the same
//! ways, and the drawing in hand goes there ([`carry`]).

mod carry;

use crate::{Command, fields, figure};
pub(crate) use carry::COMMAND as MOVE_COMMAND;
use carry::To;
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::SheetId;
use ludwig_math::curve::Plane;
use ludwig_math::tol::{EXTENT, RESOLUTION};
use ludwig_math::vec::Dir3;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Event, InSpace, Outcome, PlanePick, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Opens a new figure on any plane.",
    Entry::tool(
        &ludwig::WORK_PLANE,
        || Box::<Work>::default(),
        Call::new(call, r#"{"name":"Jamb","normal":"x","positions":[[900,0,0]]}"#),
    ),
    &[fields::NAME, fields::NORMAL, fields::POSITIONS, fields::FRAME],
);

const BAD: &str = "Pick three distinct points away from one straight line";
const NO_PLANE: &str = "Give a plane or points";
const WAYS: [&str; 6] = ["Face", "Edge", "Points", "X", "Y", "Z"];
/// The first of the ways that take one point and an axis.
const UPRIGHT: usize = 3;

fn from_points(points: &[Point3], normal: Option<&str>) -> Result<Frame, &'static str> {
    match (points, normal) {
        ([origin], Some(normal)) => {
            let n = match normal {
                "x" => Dir3::X,
                "y" => Dir3::Y,
                "z" => Dir3::Z,
                _ => return Err("Choose x, y or z"),
            };
            Ok(Frame::upright(Plane::new(*origin, n)))
        }
        ([a, b, c], None) => {
            let along = *b - *a;
            if along.length() < RESOLUTION || along.cross(*c - *a).length() < RESOLUTION * along.length() {
                return Err(BAD);
            }
            let f = Plane::through(*a, *b, *c).ok_or(BAD)?.frame;
            Ok(Frame::Plane { origin: *a, u: f.x().vec(), v: f.y().vec() })
        }
        _ => Err("Give one point and a normal, or three points"),
    }
}

/// A plane that a drawing can stand on.
fn sound(frame: &Frame) -> Result<(), String> {
    let Frame::Plane { origin, .. } = frame else { return Err("A camera is not a work plane".into()) };
    frame.check()?;
    if [origin.x, origin.y, origin.z].iter().any(|x| x.abs() > EXTENT) {
        return Err("The plane lies outside the model".into());
    }
    Ok(())
}

fn make(name: String, frame: Frame, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    sound(&frame)?;
    Ok(vec![figure::on_plane(name, frame, cx)?.1])
}

/// The plane that a call names in one of the ways a hand picks one; `None` where it names none.
fn plane(f: &Fields) -> Result<Option<To>, String> {
    let read = || Ok::<_, Error>((f.opt("frame")?, f.opt::<Vec<Point3>>("positions")?, f.opt::<String>("normal")?));
    let (frame, points, normal) = read().map_err(|why| why.to_string())?;
    Ok(Some(match (frame, points, normal.as_deref()) {
        (None, None, None) => return Ok(None),
        (Some(frame), None, None) => To::Plane(frame),
        (None, Some(points), None) => To::Axes(from_points(&points, None)?),
        (None, Some(points), normal) => To::Plane(from_points(&points, normal)?),
        _ => return Err(NO_PLANE.into()),
    }))
}

fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|why| why.to_string())?;
    let name = fields.req("name").map_err(|why| why.to_string())?;
    match plane(&fields)? {
        Some(To::Plane(frame) | To::Axes(frame)) => make(name, frame, cx),
        _ => Err(NO_PLANE.into()),
    }
}

/// What is done with the plane that is picked.
#[derive(Default)]
enum Does {
    #[default]
    Open,
    /// The drawing in hand goes there, and leaves its solids where that says so.
    Move { alone: bool },
}

/// A name that no drawing has, where the same step takes so many of them before.
fn unused(cx: &Cx, before: usize) -> String {
    let taken = |name: &String| cx.book.sheets.iter().any(|s| !s.head.meta.deleted && s.head.name == *name);
    (1..).map(|n| format!("Drawing {n}")).filter(|name| !taken(name)).nth(before).unwrap_or_default()
}

/// A drawing of one's own on that plane: its id, its name and the edit that makes it.
pub(crate) fn next(frame: Frame, before: usize, cx: &mut Cx) -> Result<(SheetId, String, Edit), String> {
    sound(&frame)?;
    let name = unused(cx, before);
    let (id, edit) = figure::on_plane(name.clone(), frame, cx)?;
    Ok((id, name, edit))
}

#[derive(Default)]
struct Work {
    way: usize,
    picks: Vec<Point3>,
    does: Does,
}

impl Work {
    fn marked(&self, out: Outcome) -> Outcome {
        let edges = match &self.picks[..] {
            [a, b] if self.way == 1 => vec![[*a, *b]],
            _ => Vec::new(),
        };
        out.in_space(InSpace { picks: self.picks.clone(), edges, ..InSpace::default() })
    }
}

impl Tool for Work {
    fn on(&mut self, _: &Event, _: &mut Cx) -> Outcome {
        Outcome::default()
    }

    fn aims(&self) -> bool {
        true
    }

    fn latching(&self) -> bool {
        false
    }

    fn plane_pick(&self) -> Option<PlanePick> {
        Some(match self.way {
            0 => PlanePick::FaceWithGuide,
            1 if self.picks.is_empty() => PlanePick::Edge,
            _ => PlanePick::Point,
        })
    }

    fn busy(&self) -> bool {
        !self.picks.is_empty()
    }

    fn abort(&mut self) -> Outcome {
        self.picks.clear();
        Outcome::clear()
    }

    fn talk(&self, at: &Where) -> Talk {
        if let Does::Move { alone } = self.does {
            return self.asks(alone, at);
        }
        let wants = match (self.way, self.picks.len()) {
            (0, _) => "Pick a flat face for a new figure",
            (1, 0) => "Pick a straight edge",
            (_, 1) => "Pick a point along the new X axis",
            (_, 2) => "Pick a point towards the new Y axis",
            _ => "Pick the origin of the new figure",
        };
        Talk::new(wants).way(&[], "Plane", self.way, &WAYS)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        let to = match act {
            Act::Cycle => {
                self.way = (self.way + 1) % WAYS.len();
                return self.abort();
            }
            Act::Close => {
                if let Does::Move { alone } = &mut self.does {
                    *alone = !*alone;
                }
                return self.marked(Outcome::clear());
            }
            Act::Plane(frame) => To::Plane(*frame),
            Act::Measure(far) if matches!(self.does, Does::Move { .. }) && self.way >= UPRIGHT => {
                To::At(self.way - UPRIGHT, *far)
            }
            Act::Edge(ends) => {
                self.picks = ends.to_vec();
                return self.marked(Outcome::clear());
            }
            Act::Position(p) => {
                if self.picks.first().is_some_and(|a| a.distance(*p) < RESOLUTION) {
                    return self.marked(Outcome::refusal(BAD));
                }
                self.picks.push(*p);
                let normal = match self.way {
                    3 => Some("x"),
                    4 => Some("y"),
                    5 => Some("z"),
                    _ if self.picks.len() < 3 => return self.marked(Outcome::clear()),
                    _ => None,
                };
                let result = from_points(&self.picks, normal);
                self.picks.pop();
                match result {
                    Ok(frame) if normal.is_some() => To::Plane(frame),
                    Ok(frame) => To::Axes(frame),
                    Err(why) => return self.marked(Outcome::refusal(why)),
                }
            }
            _ => return Outcome::default(),
        };
        let made = match (&self.does, to) {
            (Does::Move { alone }, to) => carry::edits(cx, to, *alone),
            (Does::Open, To::Plane(frame) | To::Axes(frame)) => make(unused(cx, 0), frame, cx),
            (Does::Open, To::At(..)) => return Outcome::default(),
        };
        match made {
            Ok(edits) => {
                self.picks.clear();
                let done = Outcome::done(edits);
                if let Does::Move { .. } = self.does { done.saying(carry::said(cx)) } else { done }
            }
            Err(why) => self.marked(Outcome::clear().saying(why)),
        }
    }
}
