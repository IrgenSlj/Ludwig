//! STEP as other programs write it: faces that go right round and meet themselves along a seam, circles with one corner, a ball
//! with none, other units.

use ludwig_kernel::{Imported, read_step};
use std::f64::consts::PI;

const MILLI: &str = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))";
const METRE: &str = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.))";
const INCH: &str = "(CONVERSION_BASED_UNIT('INCH',#3) LENGTH_UNIT() NAMED_UNIT(#1))";

/// A text under construction: each line gets the next number. The context is #8.
struct Text(Vec<String>);

impl Text {
    fn new(unit: &str) -> Self {
        let context = "(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#7)) \
                       GLOBAL_UNIT_ASSIGNED_CONTEXT((#4,#5,#6)) REPRESENTATION_CONTEXT('',''))";
        let lines = [
            "DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.)",
            MILLI,
            "LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#2)",
            unit,
            "(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.))",
            "(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT())",
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-7),#4,'distance','')",
            context,
        ];
        Self(lines.map(str::to_owned).to_vec())
    }

    fn add(&mut self, line: &str) -> usize {
        self.0.push(line.to_owned());
        self.0.len()
    }

    fn point(&mut self, [x, y, z]: [f64; 3]) -> usize {
        self.add(&format!("CARTESIAN_POINT('',({x:?},{y:?},{z:?}))"))
    }

    fn dir(&mut self, [x, y, z]: [f64; 3]) -> usize {
        self.add(&format!("DIRECTION('',({x:?},{y:?},{z:?}))"))
    }

    fn vertex(&mut self, at: [f64; 3]) -> usize {
        let p = self.point(at);
        self.add(&format!("VERTEX_POINT('',#{p})"))
    }

    /// A frame with x to the right.
    fn frame(&mut self, at: [f64; 3], z: [f64; 3]) -> usize {
        let (p, z, x) = (self.point(at), self.dir(z), self.dir([1.0, 0.0, 0.0]));
        self.add(&format!("AXIS2_PLACEMENT_3D('',#{p},#{z},#{x})"))
    }

    /// A whole circle from a corner back to it.
    fn round(&mut self, corner: usize, at: [f64; 3], z: [f64; 3], radius: f64) -> usize {
        let f = self.frame(at, z);
        let c = self.add(&format!("CIRCLE('',#{f},{radius:?})"));
        self.add(&format!("EDGE_CURVE('',#{corner},#{corner},#{c},.T.)"))
    }

    fn straight(&mut self, (a, from): (usize, [f64; 3]), (b, to): (usize, [f64; 3])) -> usize {
        let (p, d) = (self.point(from), self.dir([to[0] - from[0], to[1] - from[1], to[2] - from[2]]));
        let v = self.add(&format!("VECTOR('',#{d},1.)"));
        let l = self.add(&format!("LINE('',#{p},#{v})"));
        self.add(&format!("EDGE_CURVE('',#{a},#{b},#{l},.T.)"))
    }

    /// A face with one loop of edges, each forward or back.
    fn face(&mut self, surface: usize, same: bool, edges: &[(usize, bool)]) -> usize {
        let uses =
            edges.iter().map(|(e, way)| self.add(&format!("ORIENTED_EDGE('',*,*,#{e},{})", sign(*way)))).collect();
        let ring = self.add(&format!("EDGE_LOOP('',({}))", list(uses)));
        self.outlined(surface, same, ring)
    }

    fn outlined(&mut self, surface: usize, same: bool, ring: usize) -> usize {
        let bound = self.add(&format!("FACE_OUTER_BOUND('',#{ring},.T.)"));
        self.add(&format!("ADVANCED_FACE('',(#{bound}),#{surface},{})", sign(same)))
    }

    /// The solid of these faces, as the one part of a file, read.
    fn read(mut self, faces: &[usize]) -> Imported {
        let shell = self.add(&format!("CLOSED_SHELL('',({}))", list(faces.to_vec())));
        let solid = self.add(&format!("MANIFOLD_SOLID_BREP('',#{shell})"));
        let shape = self.add(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{solid}),#8)"));
        let app = self.add("APPLICATION_CONTEXT('managed model based 3d engineering')");
        let about = self.add(&format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
        let product = self.add(&format!("PRODUCT('Turned','Turned','',(#{about}))"));
        let made = self.add(&format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
        let stage = self.add(&format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
        let part = self.add(&format!("PRODUCT_DEFINITION('design','',#{made},#{stage})"));
        let its = self.add(&format!("PRODUCT_DEFINITION_SHAPE('','',#{part})"));
        self.add(&format!("SHAPE_DEFINITION_REPRESENTATION(#{its},#{shape})"));
        let data: Vec<String> = self.0.iter().enumerate().map(|(i, l)| format!("#{}={l};\n", i + 1)).collect();
        let head = "HEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
                    FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\nENDSEC;";
        let text = format!("ISO-10303-21;\n{head}\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n", data.concat());
        let mut all = read_step(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(all.len(), 1);
        all.remove(0)
    }
}

fn sign(yes: bool) -> &'static str {
    if yes { ".T." } else { ".F." }
}

fn list(lines: Vec<usize>) -> String {
    lines.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(",")
}

fn holds(part: &Imported, volume: f64, area: f64) {
    let m = part.body.measures();
    assert!((m.volume / volume - 1.0).abs() < 1e-9 && (m.area / area - 1.0).abs() < 1e-9, "{m:?}: {volume}, {area}");
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const DOWN: [f64; 3] = [0.0, 0.0, -1.0];

/// Its side is one face that meets itself along a seam, and each rim has one corner.
#[test]
fn a_rod_with_a_seam_is_read_in_every_unit() {
    for (unit, mm) in [(MILLI, 1.0), (INCH, 25.4), (METRE, 1000.0)] {
        let mut t = Text::new(unit);
        let (low, high) = ([3.0, 0.0, 0.0], [3.0, 0.0, 10.0]);
        let (a, b) = (t.vertex(low), t.vertex(high));
        let (foot, head) = (t.round(a, [0.0; 3], UP, 3.0), t.round(b, [0.0, 0.0, 10.0], UP, 3.0));
        let seam = t.straight((a, low), (b, high));
        let (at, top) = (t.frame([0.0; 3], UP), t.frame([0.0, 0.0, 10.0], UP));
        let side = t.add(&format!("CYLINDRICAL_SURFACE('',#{at},3.)"));
        let (under, over) = (t.add(&format!("PLANE('',#{at})")), t.add(&format!("PLANE('',#{top})")));
        let faces = [
            t.face(side, true, &[(foot, true), (seam, true), (head, false), (seam, false)]),
            t.face(under, false, &[(foot, false)]),
            t.face(over, true, &[(head, true)]),
        ];
        let part = t.read(&faces);
        assert_eq!(part.name, "Turned");
        holds(&part, 90.0 * PI * mm * mm * mm, 78.0 * PI * mm * mm);
    }
}

#[test]
fn a_cone_with_a_seam_to_its_tip_is_read() {
    let mut t = Text::new(MILLI);
    let (low, high) = ([3.0, 0.0, 0.0], [0.0, 0.0, 4.0]);
    let (a, b) = (t.vertex(low), t.vertex(high));
    let foot = t.round(a, [0.0; 3], UP, 3.0);
    let seam = t.straight((a, low), (b, high));
    let (at, down) = (t.frame([0.0; 3], UP), t.frame([0.0; 3], DOWN));
    let side = t.add(&format!("CONICAL_SURFACE('',#{down},3.,0.643501108793284)"));
    let under = t.add(&format!("PLANE('',#{at})"));
    let faces =
        [t.face(side, true, &[(foot, true), (seam, true), (seam, false)]), t.face(under, false, &[(foot, false)])];
    holds(&t.read(&faces), 12.0 * PI, 24.0 * PI);
}

/// One face, whose outline is one point of it.
#[test]
fn a_ball_without_an_edge_is_read() {
    let mut t = Text::new(INCH);
    let at = t.frame([5.0, 6.0, 7.0], UP);
    let ball = t.add(&format!("SPHERICAL_SURFACE('',#{at},3.)"));
    let pole = t.vertex([5.0, 6.0, 4.0]);
    let point = t.add(&format!("VERTEX_LOOP('',#{pole})"));
    let face = t.outlined(ball, true, point);
    holds(&t.read(&[face]), 36.0 * PI * 25.4 * 25.4 * 25.4, 36.0 * PI * 25.4 * 25.4);
}

/// One face with one corner, which closes on itself both ways.
#[test]
fn a_ring_with_two_seams_is_read() {
    let mut t = Text::new(MILLI);
    let corner = t.vertex([12.0, 0.0, 0.0]);
    let long = t.round(corner, [0.0; 3], UP, 12.0);
    let short = t.round(corner, [10.0, 0.0, 0.0], [0.0, -1.0, 0.0], 2.0);
    let at = t.frame([0.0; 3], UP);
    let ring = t.add(&format!("TOROIDAL_SURFACE('',#{at},10.,2.)"));
    let face = t.face(ring, true, &[(long, true), (short, true), (long, false), (short, false)]);
    holds(&t.read(&[face]), 80.0 * PI * PI, 80.0 * PI * PI);
}
