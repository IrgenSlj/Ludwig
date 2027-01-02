//! Bodies as a STEP file (ISO 10303-21, of the model-based protocol AP242), for any other program that works with solids. Every
//! surface and every edge goes out as what it is: planes, cylinders, cones, spheres, rings, lines and circles, in mm.
//!
//! A part is one product, and each place it stands in is an occurrence of it in the project's own product, so six frames are one
//! frame six times. Faces carry the names they are given.

mod read;
mod round;
mod solid;
mod spline;
mod text;
mod whole;

pub use read::{Imported, Quantity, Unread, read_step};

use crate::body::{Body, Course, Face};
use crate::check::{goes_round, shells};
use crate::draft::{Meridian, Surface, Turned};
use crate::fault::Fault;
use crate::measure::volume;
use crate::turned::half;
use ludwig_math::fitted::Fitted;
use ludwig_math::num::atan2;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3};
use std::fmt::Write;

/// One part of a file: its name, its solid, what each face is called, and where it stands. A face without a name has none.
pub struct Exported<'a> {
    pub name: &'a str,
    pub body: &'a Body,
    pub faces: &'a [String],
    pub places: &'a [Transform],
}

/// A line of the file, by its number.
type Id = usize;

struct File {
    text: String,
    last: Id,
}

/// What every product of the file refers to.
struct Common {
    product: Id,
    definition: Id,
    space: Id,
}

/// A product's definition, its shape, and the frame that shape is told in.
#[derive(Clone, Copy)]
struct Product {
    definition: Id,
    shape: Id,
    frame: Id,
}

/// The parts as the text of a file. `when` is the time as `2026-12-23T12:00:00`.
pub fn step(title: &str, when: &str, parts: &[Exported]) -> Result<String, Vec<Fault>> {
    let rising: Vec<Fault> = parts.iter().filter_map(|p| p.body.rising()).map(|face| Fault::Rising { face }).collect();
    if !rising.is_empty() {
        return Err(rising);
    }
    let mut f = File { text: String::new(), last: 0 };
    let head = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME({},{},(''),(''),'Ludwig','Ludwig','');\n\
         FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {{ 1 0 10303 442 1 1 4 }}'));\nENDSEC;\nDATA;\n",
        quoted(title),
        quoted(when)
    );
    f.text.push_str(&head);
    let loose = parts.iter().flat_map(|p| &p.body.vertices).fold(RESOLUTION, |most, v| most.max(v.tol.mm()));
    let common = f.common(loose);
    let mut stands = vec![];
    for part in parts {
        // A mirror is no place a part can be put in, so what stands in one is a shape of its own.
        let (mirrored, plain): (Vec<&Transform>, Vec<&Transform>) = part.places.iter().partition(|t| t.is_reflection());
        if !plain.is_empty() {
            let made = f.part(&common, part.name, part.body, part.faces);
            stands.extend(plain.into_iter().map(|t| (part.name, made, moved(t))));
        }
        for t in mirrored {
            let made = f.part(&common, part.name, &part.body.placed(t)?, part.faces);
            stands.push((part.name, made, Frame::WORLD));
        }
    }
    f.project(&common, title, &stands);
    f.text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    Ok(f.text)
}

fn moved(t: &Transform) -> Frame {
    Frame::new(t.apply_point(Point3::ORIGIN), t.apply_dir(Dir3::Z), Some(t.apply_dir(Dir3::X)))
}

/// A text as the format has it: what is not plain ASCII by its number.
fn quoted(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            c if (c as u32) < 0x10000 => _ = write!(out, "\\X2\\{:04X}\\X0\\", c as u32),
            c => _ = write!(out, "\\X4\\{:08X}\\X0\\", c as u32),
        }
    }
    out.push('\'');
    out
}

/// A number as the format has it: with a point always.
fn real(x: f64) -> String {
    let mut out = x.to_string();
    if !out.contains('.') {
        out.push('.');
    }
    out
}

/// Three numbers in brackets.
fn triple([x, y, z]: [f64; 3]) -> String {
    ["(", &real(x), ",", &real(y), ",", &real(z), ")"].concat()
}

/// Lines by their numbers, in brackets.
fn list(all: &[Id]) -> String {
    let mut out = String::from("(");
    for (i, id) in all.iter().enumerate() {
        _ = write!(out, "{}#{id}", if i == 0 { "" } else { "," });
    }
    out.push(')');
    out
}

fn yes(on: bool) -> &'static str {
    if on { ".T." } else { ".F." }
}

impl File {
    fn put(&mut self, line: &str) -> Id {
        self.last += 1;
        _ = writeln!(self.text, "#{}={line};", self.last);
        self.last
    }

    fn common(&mut self, loose: f64) -> Common {
        let app = self.put("APPLICATION_CONTEXT('managed model based 3d engineering')");
        self.put(&format!(
            "APPLICATION_PROTOCOL_DEFINITION('international standard','ap242_managed_model_based_3d_engineering',2014,#{app})"
        ));
        let product = self.put(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
        let definition = self.put(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
        let length = self.put("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
        let angle = self.put("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
        let solid = self.put("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
        let within = self.put(&format!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{length},'distance_accuracy_value','')",
            real(loose)
        ));
        let space = self.put(&format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{within}))\
             GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid}))REPRESENTATION_CONTEXT('',''))"
        ));
        Common { product, definition, space }
    }

    fn point(&mut self, p: Point3) -> Id {
        self.put(&format!("CARTESIAN_POINT('',{})", triple([p.x, p.y, p.z])))
    }

    fn dir(&mut self, d: Dir3) -> Id {
        let d = d.vec();
        self.put(&format!("DIRECTION('',{})", triple([d.x, d.y, d.z])))
    }

    fn frame(&mut self, at: Point3, z: Dir3, x: Dir3) -> Id {
        let (at, z, x) = (self.point(at), self.dir(z), self.dir(x));
        self.put(&format!("AXIS2_PLACEMENT_3D('',#{at},#{z},#{x})"))
    }

    fn placed(&mut self, f: &Frame) -> Id {
        self.frame(f.origin, f.z(), f.x())
    }

    /// A product of this name, and its definition.
    fn product(&mut self, common: &Common, name: &str) -> Id {
        let (name, context, stage) = (quoted(name), common.product, common.definition);
        let product = self.put(&format!("PRODUCT({name},{name},'',(#{context}))"));
        self.put(&format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{product}))"));
        let form = self.put(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
        self.put(&format!("PRODUCT_DEFINITION('design','',#{form},#{stage})"))
    }

    /// Says that a definition has this shape.
    fn shaped(&mut self, definition: Id, shape: Id) {
        let has = self.put(&format!("PRODUCT_DEFINITION_SHAPE('','',#{definition})"));
        self.put(&format!("SHAPE_DEFINITION_REPRESENTATION(#{has},#{shape})"));
    }

    fn part(&mut self, common: &Common, name: &str, body: &Body, faces: &[String]) -> Product {
        let definition = self.product(common, name);
        let frame = self.placed(&Frame::WORLD);
        let mut items = vec![frame];
        items.extend(self.solids(name, body, faces));
        let (items, space) = (list(&items), common.space);
        let shape = self.put(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',{items},#{space})"));
        self.shaped(definition, shape);
        Product { definition, shape, frame }
    }

    /// The product all others stand in.
    fn project(&mut self, common: &Common, title: &str, stands: &[(&str, Product, Frame)]) {
        let definition = self.product(common, title);
        let mut frames = vec![self.placed(&Frame::WORLD)];
        for (_, _, at) in stands {
            frames.push(self.placed(at));
        }
        let shape = self.put(&format!("SHAPE_REPRESENTATION('',{},#{})", list(&frames), common.space));
        self.shaped(definition, shape);
        for (i, (name, part, _)) in stands.iter().enumerate() {
            let (n, name, at) = (i + 1, quoted(name), frames[i + 1]);
            let Product { definition: own, shape: own_shape, frame } = part;
            let stands = self.put(&format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE('{n}',{name},'',#{definition},#{own},$)"));
            let has = self.put(&format!("PRODUCT_DEFINITION_SHAPE('','',#{stands})"));
            let by = self.put(&format!("ITEM_DEFINED_TRANSFORMATION('','',#{frame},#{at})"));
            let to = self.put(&format!(
                "(REPRESENTATION_RELATIONSHIP('','',#{own_shape},#{shape})\
                 REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{by})SHAPE_REPRESENTATION_RELATIONSHIP())"
            ));
            self.put(&format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{to},#{has})"));
        }
    }

    /// Cubics end to end: one spline with a knot of three where one goes over into the next.
    fn cubics(&mut self, f: &Fitted) -> Id {
        let points: Vec<Id> = f.points().iter().map(|p| self.point(*p)).collect();
        let last = f.count();
        let many: Vec<&str> = (0..=last).map(|k| if k == 0 || k == last { "4" } else { "3" }).collect();
        let knots: Vec<String> = (0..=last).map(|k| real(k as f64)).collect();
        let (points, many, knots) = (list(&points), many.join(","), knots.join(","));
        self.put(&format!(
            "B_SPLINE_CURVE_WITH_KNOTS('',3,{points},.UNSPECIFIED.,.F.,.F.,({many}),({knots}),.UNSPECIFIED.)"
        ))
    }

    /// Every separate solid of a body, each with the cavities in it.
    fn solids(&mut self, name: &str, body: &Body, names: &[String]) -> Vec<Id> {
        let corners: Vec<(Id, Id)> = body
            .vertices
            .iter()
            .map(|v| {
                let at = self.point(v.at);
                (at, self.put(&format!("VERTEX_POINT('',#{at})")))
            })
            .collect();
        // Each edge once, by both its uses, and the vertex it starts at.
        let mut edges: Vec<Option<(Id, usize)>> = vec![None; body.coedges.len()];
        for (c, it) in body.coedges.iter().enumerate() {
            if edges[c].is_some() {
                continue;
            }
            let ends = it.arc.map_or([it.from, body.coedges[it.next].from], |a| body.arcs[a].ends);
            let curve = match body.course(c) {
                Course::Straight([a, b]) => {
                    let way = self.dir(Dir3::new(b - a).expect("an edge has a length"));
                    let along = self.put(&format!("VECTOR('',#{way},1.)"));
                    self.put(&format!("LINE('',#{},#{along})", corners[it.from].0))
                }
                Course::Round(arc) => {
                    let at = self.placed(&arc.circle.frame);
                    self.put(&format!("CIRCLE('',#{at},{})", real(arc.circle.radius)))
                }
                Course::Oval(arc) => {
                    let axis = Dir3::new(arc.long.cross(arc.short)).expect("an ellipse has two axes");
                    let at = self.placed(&Frame::new(arc.center, axis, Dir3::new(arc.long)));
                    let [long, short] = [arc.long, arc.short].map(|v| real(v.length()));
                    self.put(&format!("ELLIPSE('',#{at},{long},{short})"))
                }
                Course::Fitted(f) => self.cubics(&f),
                Course::Helix(_) => unreachable!("its body is refused"),
            };
            let [a, b] = ends.map(|v| corners[v].1);
            let edge = self.put(&format!("EDGE_CURVE('',#{a},#{b},#{curve},.T.)"));
            (edges[c], edges[it.twin]) = (Some((edge, ends[0])), Some((edge, ends[0])));
        }
        let mut shells: Vec<Vec<Id>> = vec![vec![]; body.shells];
        for (i, face) in body.faces.iter().enumerate() {
            let mut bounds = vec![];
            for (n, l) in face.loops.iter().enumerate() {
                let uses: Vec<Id> = l
                    .clone()
                    .map(|c| {
                        let (edge, start) = edges[c].expect("every use has its edge");
                        let along = yes(start == body.coedges[c].from);
                        self.put(&format!("ORIENTED_EDGE('',*,*,#{edge},{along})"))
                    })
                    .collect();
                let ring = self.put(&format!("EDGE_LOOP('',{})", list(&uses)));
                let kind = if n == 0 { "FACE_OUTER_BOUND" } else { "FACE_BOUND" };
                bounds.push(self.put(&format!("{kind}('',#{ring},.T.)")));
            }
            let (surface, same) = self.surface(body, face);
            let name = quoted(names.get(i).map_or("", String::as_str));
            let (bounds, same) = (list(&bounds), yes(same));
            shells[face.shell].push(self.put(&format!("ADVANCED_FACE({name},{bounds},#{surface},{same})")));
        }
        let name = quoted(name);
        let shells: Vec<Id> = shells.iter().map(|s| self.put(&format!("CLOSED_SHELL('',{})", list(s)))).collect();
        let rooms = body.rooms();
        let solid = |(outer, voids): (usize, Vec<usize>)| {
            let outer = shells[outer];
            if voids.is_empty() {
                return self.put(&format!("MANIFOLD_SOLID_BREP({name},#{outer})"));
            }
            // A cavity's faces look into it, out of the solid, as the format asks.
            let voids: Vec<Id> =
                voids.iter().map(|v| self.put(&format!("ORIENTED_CLOSED_SHELL('',*,#{},.T.)", shells[*v]))).collect();
            self.put(&format!("BREP_WITH_VOIDS({name},#{outer},{})", list(&voids)))
        };
        rooms.into_iter().map(solid).collect()
    }

    /// A face's surface, and whether that looks the way the face does: a round one always looks away from its axis or centre.
    fn surface(&mut self, body: &Body, face: &Face) -> (Id, bool) {
        let t = match &face.surface {
            Surface::Plane(p) => {
                let at = self.placed(&p.frame);
                return (self.put(&format!("PLANE('',#{at})")), true);
            }
            Surface::Cylinder(c) => {
                let at = self.placed(&c.axis);
                return (self.put(&format!("CYLINDRICAL_SURFACE('',#{at},{})", real(c.radius))), !c.hollow);
            }
            Surface::Turned(t) => t,
            Surface::Rising(_) => unreachable!("its body is refused"),
        };
        let Turned { axis, meridian } = t;
        let above = |y: f64| axis.origin + axis.z() * y;
        match meridian {
            Meridian::Line(l) => {
                // Told at its widest place, along the axis the way it widens.
                let far = face.loops[0].clone().map(|c| half(axis, body.vertices[body.coedges[c].from].at).0);
                let q = far.reduce(|a, b| if b.x > a.x { b } else { a }).expect("a face has corners");
                let widens = l.dir.x() * l.dir.y() > 0.0;
                let at = self.frame(above(q.y), if widens { axis.z() } else { -axis.z() }, axis.x());
                let slope = atan2(l.dir.x().abs(), l.dir.y().abs());
                let cone = format!("CONICAL_SURFACE('',#{at},{},{})", real(q.x), real(slope));
                (self.put(&cone), meridian.front(q).x > 0.0)
            }
            Meridian::Arc { circle, ccw } => {
                let (centre, wide, r) = (above(circle.center.y), circle.center.x, real(circle.radius));
                if wide < -RESOLUTION {
                    // Less than half a circle, turned about its chord. As a ring that goes through itself its inner part would
                    // be meant, and readers do not agree on which way round that goes.
                    let at = self.frame(centre + axis.x() * wide, -axis.y(), axis.x());
                    let round = self.put(&format!("CIRCLE('',#{at},{r})"));
                    let end = atan2((circle.radius * circle.radius - wide * wide).sqrt(), -wide);
                    let (from, to) = (real(-end), real(end));
                    let arc = self.put(&format!(
                        "TRIMMED_CURVE('',#{round},(PARAMETER_VALUE({from})),(PARAMETER_VALUE({to})),.T.,.PARAMETER.)"
                    ));
                    let (foot, way) = (self.point(axis.origin), self.dir(axis.z()));
                    let about = self.put(&format!("AXIS1_PLACEMENT('',#{foot},#{way})"));
                    return (self.put(&format!("SURFACE_OF_REVOLUTION('',#{arc},#{about})")), *ccw);
                }
                let at = self.frame(centre, axis.z(), axis.x());
                let line = if wide <= RESOLUTION {
                    format!("SPHERICAL_SURFACE('',#{at},{r})")
                } else if wide >= circle.radius {
                    format!("TOROIDAL_SURFACE('',#{at},{},{r})", real(wide))
                } else {
                    // The ring goes through its own axis, and the face is on the part outside.
                    format!("DEGENERATE_TOROIDAL_SURFACE('',#{at},{},{r},.T.)", real(wide))
                };
                (self.put(&line), *ccw)
            }
        }
    }
}

impl Body {
    /// Each shell that solid lies in, with the cavities right inside it.
    fn rooms(&self) -> Vec<(usize, Vec<usize>)> {
        let own = shells(self);
        let volumes: Vec<f64> = own.iter().map(|faces| volume(self, faces)).collect();
        let mut rooms: Vec<(usize, Vec<usize>)> =
            (0..self.shells).filter(|s| volumes[*s] > 0.0).map(|s| (s, vec![])).collect();
        for void in (0..self.shells).filter(|s| volumes[*s] <= 0.0) {
            let face = &self.faces[own[void][0]];
            let p = self.vertices[self.coedges[face.loops[0].start].from].at;
            let round = rooms.iter_mut().filter(|(s, _)| goes_round(self, &own[*s], p) == Some(true));
            if let Some(room) = round.min_by(|a, b| volumes[a.0].total_cmp(&volumes[b.0])) {
                room.1.push(void);
            }
        }
        rooms
    }
}
