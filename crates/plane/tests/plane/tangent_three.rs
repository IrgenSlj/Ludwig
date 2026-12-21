//! M4.4 case table. Closed forms constrain the solver independently of the OCCT capture.

use ludwig_math::curve::Line2;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use ludwig_plane::curve::Circle;
use ludwig_plane::tangent::{Support, TangentError, tangent_three};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../../fixtures/plane/tangent_three.json");
const TOL: Tol = Tol::RESOLUTION;

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn support(v: &Value) -> Support {
    let at = Point2::new(num(&v[1]), num(&v[2]));
    match v[0].as_str().unwrap() {
        "l" => Support::Line(Line2 { origin: at, dir: Dir2::new(Vec2::new(num(&v[3]), num(&v[4]))).unwrap() }),
        "c" => Support::Circle(Circle::new(at, num(&v[3]), TOL).unwrap()),
        tag => panic!("unknown support {tag}"),
    }
}

#[derive(Debug)]
struct Candidate {
    circle: Circle,
    contacts: [Point2; 3],
}

impl Candidate {
    fn read(v: &Value) -> Self {
        Self {
            circle: Circle::new(Point2::new(num(&v[0]), num(&v[1])), num(&v[2]), TOL).unwrap(),
            contacts: std::array::from_fn(|i| Point2::new(num(&v[3 + i][0]), num(&v[3 + i][1]))),
        }
    }

    fn near(&self, other: &Self) -> bool {
        let within = |a: Point2, b: Point2| a.distance(b) <= TOL.mm();
        within(self.circle.center(), other.circle.center())
            && (self.circle.radius() - other.circle.radius()).abs() <= TOL.mm()
            && self.contacts.iter().zip(other.contacts).all(|(&a, b)| within(a, b))
    }

    fn check(&self, name: &str, supports: [Support; 3]) {
        let radius = self.circle.radius();
        // The narrow case still has a useful relative residual check.
        let eps = (radius * 1e-4).min(1e-8);
        for (carrier, contact) in supports.into_iter().zip(self.contacts) {
            let radial = self.circle.center() - contact;
            assert!((radial.length() - radius).abs() <= eps, "{name}: {self:?}");
            let (on, along) = match carrier {
                Support::Line(l) => (l.signed_distance(contact).abs(), l.dir.vec().dot(radial).abs()),
                Support::Circle(c) => {
                    let normal = Dir2::new(contact - c.center()).unwrap();
                    ((contact.distance(c.center()) - c.radius()).abs(), normal.vec().cross(radial).abs())
                }
                Support::Arc(_) => unreachable!("carrier-only experiment"),
            };
            assert!(on <= eps && along <= eps, "{name}: {self:?}, on={on}, along={along}");
        }
    }
}

#[test]
fn analytic_and_occt_three_tangent_case_table() {
    let file: Value = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(file["format"], "ludwig.fixture.plane-tangent-three/1");
    assert_eq!(file["occt"], "7.9.3");
    let read = |rows: &Value| rows.as_array().unwrap().iter().map(Candidate::read).collect::<Vec<_>>();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let supports = std::array::from_fn(|i| support(&case["supports"][i]));
        let expected = read(&case["expect"]);
        let oracle = read(&case["oracle"]["solutions"]);
        assert_eq!(case["oracle"]["status"], "done");
        assert_eq!(case["oracle"]["same_support"], 0);
        for s in expected.iter().chain(&oracle) {
            s.check(name, supports);
        }
        for (i, s) in expected.iter().enumerate() {
            assert!(!expected[..i].iter().any(|e| e.near(s)), "{name}: repeated analytic answer");
        }
        for (i, s) in oracle.iter().enumerate() {
            assert!(!oracle[..i].iter().any(|e| e.near(s)), "{name}: repeated oracle answer");
            assert_eq!(expected.iter().filter(|e| e.near(s)).count(), 1, "{name}: unexpected OCCT answer {s:?}");
        }
        match name {
            "three_equal_circles_translated" => {
                assert_eq!((expected.len(), oracle.len()), (8, 2), "pinned oracle loses six branches");
                let base =
                    file["cases"].as_array().unwrap().iter().find(|c| c["name"] == "three_equal_circles").unwrap();
                let shift = Vec2::new(8_500_000.0, -7_000_000.0);
                for s in read(&base["expect"]) {
                    let shifted = Candidate {
                        circle: Circle::new(s.circle.center() + shift, s.circle.radius(), TOL).unwrap(),
                        contacts: s.contacts.map(|p| p + shift),
                    };
                    assert!(expected.iter().any(|e| e.near(&shifted)));
                }
            }
            "repeated_line_in_strip" => {
                assert_eq!(case["classification"], "family");
                assert!(expected.is_empty() && oracle.is_empty());
                // Any horizontal coordinate works for a radius-10 circle centred on y=10.
                for x in [-25.0, 0.0, 10.0] {
                    let candidate = Candidate {
                        circle: Circle::new(Point2::new(x, 10.0), 10.0, TOL).unwrap(),
                        contacts: [Point2::new(x, 0.0), Point2::new(x, 0.0), Point2::new(x, 20.0)],
                    };
                    candidate.check(name, supports);
                }
            }
            _ => {
                let count = match name {
                    "three_distinct_parallel_lines" => 0,
                    "narrow_strip_and_perpendicular_line" | "line_and_two_equal_circles" => 2,
                    "right_triangle" | "strip_and_circle" => 4,
                    "three_equal_circles" => 8,
                    _ => panic!("unqualified case {name}"),
                };
                assert_eq!((expected.len(), oracle.len()), (count, count), "{name}");
            }
        }
    }
}

#[test]
fn solver_matches_the_case_table_in_every_support_order() {
    let file: Value = serde_json::from_str(FIXTURE).unwrap();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let supports: [Support; 3] = std::array::from_fn(|i| support(&case["supports"][i]));
        let expected: Vec<_> = case["expect"].as_array().unwrap().iter().map(Candidate::read).collect();
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let carriers = order.map(|i| supports[i]);
            let got = tangent_three(carriers, TOL);
            if case["classification"] == "family" {
                assert_eq!(got, Err(TangentError::Family), "{name}, {order:?}");
                continue;
            }
            let got = got.unwrap_or_else(|e| panic!("{name}, {order:?}: {e:?}"));
            assert_eq!(got.len(), expected.len(), "{name}, {order:?}");
            for answer in got {
                let candidate = Candidate { circle: answer.circle, contacts: answer.contacts };
                candidate.check(name, carriers);
                assert!(
                    expected.iter().any(
                        |e| candidate.near(&Candidate { circle: e.circle, contacts: order.map(|i| e.contacts[i]) })
                    ),
                    "{name}, {order:?}: {candidate:?}"
                );
            }
        }
    }
}
