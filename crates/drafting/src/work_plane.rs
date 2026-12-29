//! Work plane (V348). A new figure takes the plane and leaves the old drawing alone.
use crate::{Command, fields, figure};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_math::curve::Plane;
use ludwig_math::tol::{EXTENT, RESOLUTION};
use ludwig_math::vec::Dir3;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Event, InSpace, Outcome, PlanePick, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Opens a new figure on a plane without moving the drawing.",
    Entry::tool(
        &ludwig::WORK_PLANE,
        || Box::<Work>::default(),
        Call::new(call, r#"{"name":"Jamb","normal":"x","positions":[[900,0,0]]}"#),
    ),
    &[
        fields::NAME,
        ("normal", r#"{"enum":["x","y","z"],"description":"Normal of a plane through one point."}"#),
        (
            "positions",
            r#"{"type":"array","minItems":1,"maxItems":3,"items":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}},"description":"World coordinates in mm. One origin with normal, or origin, point along X and point towards Y."}"#,
        ),
        (
            "frame",
            r#"{"type":"object","description":"An exact plane instead of points. Give kind plane, origin, u and v as triples with perpendicular unit axes."}"#,
        ),
    ],
);

const BAD: &str = "Pick three distinct points away from one straight line";
const WAYS: [&str; 6] = ["Face", "Edge", "Points", "X", "Y", "Z"];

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

fn make(name: String, frame: Frame, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let Frame::Plane { origin, .. } = frame else { return Err("A camera is not a work plane".into()) };
    frame.check()?;
    if [origin.x, origin.y, origin.z].iter().any(|x| x.abs() > EXTENT) {
        return Err("The plane lies outside the model".into());
    }
    Ok(vec![figure::on_plane(name, frame, cx)?.1])
}

fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        Ok::<_, Error>((
            f.req("name")?,
            f.opt::<String>("normal")?,
            f.opt::<Vec<Point3>>("positions")?,
            f.opt("frame")?,
        ))
    };
    let (name, normal, points, frame) = read().map_err(|why| why.to_string())?;
    let frame = match (frame, points, normal.as_deref()) {
        (Some(frame), None, None) => frame,
        (None, Some(points), normal) => from_points(&points, normal)?,
        _ => return Err("Give a plane or points".into()),
    };
    make(name, frame, cx)
}

#[derive(Default)]
struct Work {
    way: usize,
    picks: Vec<Point3>,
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

    fn talk(&self, _: &Where) -> Talk {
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
        let frame = match act {
            Act::Cycle => {
                self.way = (self.way + 1) % WAYS.len();
                return self.abort();
            }
            Act::Plane(frame) => *frame,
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
                    Ok(frame) => frame,
                    Err(why) => return self.marked(Outcome::refusal(why)),
                }
            }
            _ => return Outcome::default(),
        };
        let mut n = 1;
        let name = loop {
            let name = format!("Drawing {n}");
            if !cx.book.sheets.iter().any(|s| !s.head.meta.deleted && s.head.name == name) {
                break name;
            }
            n += 1;
        };
        match make(name, frame, cx) {
            Ok(edits) => {
                self.picks.clear();
                Outcome::done(edits)
            }
            Err(why) => self.marked(Outcome::clear().saying(why)),
        }
    }
}
