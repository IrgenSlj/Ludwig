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

    /// The solid of these faces, as the one part of a file, which tells its volume and its area or does not.
    fn file(mut self, faces: &[usize], told: Option<[f64; 2]>) -> String {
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
        for (value, name, kind, power) in told
            .into_iter()
            .flat_map(|[volume, area]| [(volume, "volume", "VOLUME", 3), (area, "surface area", "AREA", 2)])
        {
            let power = self.add(&format!("DERIVED_UNIT_ELEMENT(#4,{power}.)"));
            let unit = self.add(&format!("DERIVED_UNIT((#{power}))"));
            let item = format!("MEASURE_REPRESENTATION_ITEM('{name} measure',{kind}_MEASURE({value:?}),#{unit})");
            let item = self.add(&item);
            let has = self.add(&format!("REPRESENTATION('{name}',(#{item}),#8)"));
            let what = self.add(&format!("PROPERTY_DEFINITION('geometric validation property','{name}',#{part})"));
            self.add(&format!("PROPERTY_DEFINITION_REPRESENTATION(#{what},#{has})"));
        }
        let data: Vec<String> = self.0.iter().enumerate().map(|(i, l)| format!("#{}={l};\n", i + 1)).collect();
        let head = "HEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
                    FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\nENDSEC;";
        format!("ISO-10303-21;\n{head}\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n", data.concat())
    }

    fn read(self, faces: &[usize]) -> Imported {
        let text = self.file(faces, None);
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

/// What the file says of itself is what the body holds, or the part is refused. Other programs sum up a ball's faces, so a few in ten
/// thousand are no fault.
#[test]
fn a_part_is_what_its_file_says_it_is() {
    let (volume, area) = (36.0 * PI, 36.0 * PI);
    let ball = |told: [f64; 2]| {
        let mut t = Text::new(INCH);
        let at = t.frame([0.0; 3], UP);
        let ball = t.add(&format!("SPHERICAL_SURFACE('',#{at},3.)"));
        let pole = t.vertex([0.0, 0.0, -3.0]);
        let point = t.add(&format!("VERTEX_LOOP('',#{pole})"));
        let face = t.outlined(ball, true, point);
        read_step(&t.file(&[face], Some(told)))
    };
    assert!(ball([volume, area]).is_ok() && ball([volume * 1.0004, area * 0.9996]).is_ok());
    let told = |told: [f64; 2]| ball(told).unwrap_err().to_string();
    assert_eq!(told([volume * 1.01, area]), "Turned has a volume of 1853333 mm3, and its file says 1871867");
    assert_eq!(told([volume, area / 2.0]), "Turned has an area of 72966 mm2, and its file says 36483");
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

/// The piece of a cone beyond a plane, its foot 5 mm wide and its tip 5 mm up. It starts at the chord 3 mm from the axis, where the
/// plane and the foot meet; `curve` is the line of its other edge there, and the plane looks back along `n`. What it holds is the cone
/// from the tip over the foot's piece, with the one over the plane's piece of this area and distance put to it.
fn slice(t: Text, curve: usize, n: [f64; 3], [flat, away, side]: [f64; 3]) {
    let mut t = t;
    let (one, two) = ([3.0, 4.0, 0.0], [3.0, -4.0, 0.0]);
    let (a, b) = (t.vertex(one), t.vertex(two));
    let (at, down, face) = (t.frame([0.0; 3], UP), t.frame([0.0; 3], DOWN), t.point(one));
    let round = t.add(&format!("CIRCLE('',#{at},5.)"));
    let rim = t.add(&format!("EDGE_CURVE('',#{b},#{a},#{round},.T.)"));
    let chord = t.straight((b, two), (a, one));
    let bend = t.add(&format!("EDGE_CURVE('',#{a},#{b},#{curve},.T.)"));
    let n = t.dir(n);
    let cut = t.add(&format!("AXIS2_PLACEMENT_3D('',#{face},#{n},$)"));
    let cone = t.add(&format!("CONICAL_SURFACE('',#{down},5.,0.785398163397448)"));
    let [under, cut] = [at, cut].map(|at| t.add(&format!("PLANE('',#{at})")));
    let faces = [
        t.face(under, false, &[(rim, false), (chord, true)]),
        t.face(cut, true, &[(chord, false), (bend, false)]),
        t.face(cone, true, &[(rim, true), (bend, true)]),
    ];
    let m = t.read(&faces).body.measures();
    let foot = 25.0 * 0.6f64.acos() - 12.0;
    let (volume, area) = ((5.0 * foot + away * flat) / 3.0, foot + flat + 2.0f64.sqrt() * side);
    // The curve is within a millionth of a millimetre of the true one.
    assert!((m.volume - volume).abs() < 1e-6 * area && (m.area - area).abs() < 1e-5, "{m:?}: {volume}, {area}");
}

/// A plane along the cone's side cuts it in a parabola, which three points of a spline hold exactly. The tip is in the piece.
#[test]
fn a_parabola_is_read_as_a_spline_and_by_its_name() {
    let side = 25.0 * 0.8f64.asin() + 28.0 / 3.0;
    let told = [128.0 / (3.0 * 2.0f64.sqrt()), 2.0f64.sqrt(), side];
    let mut t = Text::new(MILLI);
    let points = [[3.0, 4.0, 0.0], [-5.0, 0.0, 8.0], [3.0, -4.0, 0.0]].map(|p| t.point(p)).to_vec();
    let points = list(points);
    let curve = t.add(&format!(
        "B_SPLINE_CURVE_WITH_KNOTS('',2,({points}),.PARABOLIC_ARC.,.F.,.F.,(3,3),(-1.,1.),.UNSPECIFIED.)"
    ));
    slice(t, curve, [-1.0, 0.0, -1.0], told);
    // On its plane y² = 4 f x: 16 across at the chord, which lies 4√2 down from the top.
    let mut t = Text::new(MILLI);
    let (top, n, down) = (t.point([-1.0, 0.0, 4.0]), t.dir([1.0, 0.0, 1.0]), t.dir([1.0, 0.0, -1.0]));
    let at = t.add(&format!("AXIS2_PLACEMENT_3D('',#{top},#{n},#{down})"));
    let curve = t.add(&format!("PARABOLA('',#{at},{:?})", 0.5f64.sqrt()));
    slice(t, curve, [-1.0, 0.0, -1.0], told);
}

/// A plane beside the axis cuts a hyperbola, (5 - z)² - y² = 9.
#[test]
fn a_hyperbola_is_read() {
    let mut t = Text::new(MILLI);
    let (middle, n, down) = (t.point([3.0, 0.0, 5.0]), t.dir([1.0, 0.0, 0.0]), t.dir([0.0, 0.0, -1.0]));
    let at = t.add(&format!("AXIS2_PLACEMENT_3D('',#{middle},#{n},#{down})"));
    let curve = t.add(&format!("HYPERBOLA('',#{at},3.,3.)"));
    // The tip lies on the far side of the plane, so the cone over this face is taken away.
    slice(t, curve, [-1.0, 0.0, 0.0], [20.0 - 9.0 * 3.0f64.ln(), -3.0, 25.0 * 0.6f64.acos() - 12.0]);
}

/// A rod cut aslant, its ellipse told as a spline with weights that closes in one corner, where the seam ends.
#[test]
fn a_closed_spline_with_weights_is_read() {
    let mut t = Text::new(MILLI);
    let (low, high) = ([3.0, 0.0, 0.0], [3.0, 0.0, 12.25]);
    let (a, b) = (t.vertex(low), t.vertex(high));
    let foot = t.round(a, [0.0; 3], UP, 3.0);
    let round = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0)];
    let points = round.map(|(x, y)| t.point([3.0 * f64::from(x), 3.0 * f64::from(y), 10.0 + 2.25 * f64::from(x)]));
    let (points, w) = (list(points.to_vec()), 0.5f64.sqrt());
    let curve = t.add(&format!(
        "(BOUNDED_CURVE() B_SPLINE_CURVE(2,({points}),.UNSPECIFIED.,.T.,.F.) \
         B_SPLINE_CURVE_WITH_KNOTS((3,2,2,2,3),(0.,1.,2.,3.,4.),.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() \
         RATIONAL_B_SPLINE_CURVE((1.,{w:?},1.,{w:?},1.,{w:?},1.,{w:?},1.)) REPRESENTATION_ITEM(''))"
    ));
    let head = t.add(&format!("EDGE_CURVE('',#{b},#{b},#{curve},.T.)"));
    let seam = t.straight((a, low), (b, high));
    let (at, top) = (t.frame([0.0; 3], UP), t.point([0.0, 0.0, 10.0]));
    let n = t.dir([-0.75, 0.0, 1.0]);
    let top = t.add(&format!("AXIS2_PLACEMENT_3D('',#{top},#{n},$)"));
    let side = t.add(&format!("CYLINDRICAL_SURFACE('',#{at},3.)"));
    let [under, over] = [at, top].map(|at| t.add(&format!("PLANE('',#{at})")));
    let faces = [
        t.face(side, true, &[(foot, true), (seam, true), (head, false), (seam, false)]),
        t.face(under, false, &[(foot, false)]),
        t.face(over, true, &[(head, true)]),
    ];
    let m = t.read(&faces).body.measures();
    let (volume, area) = (90.0 * PI, 80.25 * PI);
    assert!((m.volume - volume).abs() < 1e-6 * area && (m.area - area).abs() < 1e-5, "{m:?}: {volume}, {area}");
}
