//! The single qualification runner. Drives any [`KernelAdapter`] through the
//! fixture and records every step and check; it never decides pass/fail from
//! the backend's own claims.

use std::path::Path;
use std::time::Instant;

use ludwig_geometry::budget::Quantity;
use ludwig_geometry::kernel::{Bounds, CurveKind, KernelAdapter, SectionPlane, ShapeKey};
use ludwig_geometry::profile::loop_signed_area;
use ludwig_geometry::units::LengthUnit;
use ludwig_geometry::{DVec2, DVec3};
use serde_json::json;

use crate::fixture::Fixture;
use crate::part::{Edit, PartState};
use crate::report::{Check, Report, Step};

/// One recorded result, passed to the observer as soon as it exists.
#[derive(Debug, Clone, Copy)]
pub enum Event<'a> {
    Step(&'a Step),
    Check(&'a Check),
}

/// Runs the whole fixture. `scratch` receives the STEP files.
pub fn run(fixture: &Fixture, kernel: &mut dyn KernelAdapter, scratch: &Path) -> Report {
    run_observed(fixture, kernel, scratch, &mut |_| {})
}

/// [`run`], reporting every step and check to `observe` as it is recorded, so
/// a caller can stream progress or keep a partial report if a kernel call hangs.
pub fn run_observed(
    fixture: &Fixture,
    kernel: &mut dyn KernelAdapter,
    scratch: &Path,
    observe: &mut dyn FnMut(Event<'_>),
) -> Report {
    let backend = kernel.info().into();
    let mut r = Run { f: fixture, k: kernel, steps: Vec::new(), checks: Vec::new(), observe };
    r.all(scratch);
    Report::new(fixture.name.clone(), backend, r.steps, r.checks)
}

struct Run<'a> {
    f: &'a Fixture,
    k: &'a mut dyn KernelAdapter,
    steps: Vec<Step>,
    checks: Vec<Check>,
    observe: &'a mut dyn FnMut(Event<'_>),
}

const AXES: [&str; 3] = ["x", "y", "z"];

impl Run<'_> {
    fn all(&mut self, scratch: &Path) {
        let f = self.f;
        let mut doc = f.document();
        let e = &f.expected;

        // 1–3: profile, prism, through-cut; validate and measure.
        let Some(part) = self.regenerate("base", doc.state()) else { return };
        self.check_solid("base", part, e.volume_mm3, Some(e.bbox));
        self.check_arc_edges("base", part);

        // 4: occurrences.
        let base_bbox = e.bbox;
        for (i, placement) in doc.state().occurrences.clone().iter().enumerate() {
            let label = format!("occurrence[{i}]");
            if let Some(occ) = self.step(&format!("{label}.place"), |k| k.place(part, placement)) {
                let corners = corners(&base_bbox).map(|c| placement.transform_point(c));
                self.check_solid(&label, occ, e.volume_mm3, Some(enclosing(&corners)));
                self.k.release(occ);
            }
        }

        // 6: section.
        self.check_section("base", part, e.net_area_mm2);

        // 7–8: exchange.
        for unit in f.step_write_units.clone() {
            self.exchange(part, unit, scratch);
        }
        self.k.release(part);

        // 5: edit one shared dimension under single-writer revisions.
        let rev = doc.revision();
        let width = self.propose(&doc, rev, &f.width_edit, "edit.width");
        let concurrent =
            self.propose(&doc, rev, &Edit::SetDepth { depth_mm: doc.state().depth.mm() }, "edit.concurrent");
        if let Some(p) = width
            && let Some(edited) = self.regenerate("edited", &p.state)
        {
            self.check_solid("edited", edited, e.edited_volume_mm3, Some(e.bbox));
            self.check_section("edited", edited, e.edited_net_area_mm2);
            self.k.release(edited);
            let committed = doc.commit(p).map_err(|e| e.code);
            self.check(Check::equal("edit.width.commit", Ok(rev + 1), committed));
        }
        if let Some(stale) = concurrent {
            let before = doc.fingerprint();
            let got = doc.commit(stale).map(|_| ()).map_err(|e| e.code);
            self.check(Check::equal("edit.stale_commit.error", Err("stale_revision"), got));
            self.check(Check::equal("edit.stale_commit.state_unchanged", before, doc.fingerprint()));
        }

        // Failure cases: typed error, committed state untouched.
        for case in &f.failure_cases {
            let (rev, before) = (doc.revision(), doc.fingerprint());
            let got = doc.propose(rev, &case.edit).map(|_| ()).map_err(|e| e.code.to_owned());
            self.check(Check::equal(format!("failure.{}.error", case.id), Err(case.expect_error.clone()), got));
            self.check(Check::equal(
                format!("failure.{}.state_unchanged", case.id),
                (rev, before),
                (doc.revision(), doc.fingerprint()),
            ));
        }
        // The committed part still regenerates to the same solid.
        if let Some(again) = self.regenerate("after_failures", doc.state()) {
            self.check_solid("after_failures", again, e.edited_volume_mm3, None);
            self.k.release(again);
        }

        for case in &f.valid_cases {
            let label = format!("valid.{}", case.id);
            if let Some(p) = self.propose(&doc, doc.revision(), &case.edit, &label)
                && let Some(s) = self.regenerate(&label, &p.state)
            {
                self.check_solid(&label, s, case.volume_mm3, None);
                self.check_section(&label, s, case.net_area_mm2);
                self.k.release(s);
            }
        }

        self.georef();
    }

    /// Runs one kernel step, recording its time and any error.
    fn step<T>(
        &mut self,
        name: &str,
        op: impl FnOnce(&mut dyn KernelAdapter) -> Result<T, ludwig_geometry::kernel::KernelError>,
    ) -> Option<T> {
        let t = Instant::now();
        let out = op(&mut *self.k);
        let millis = t.elapsed().as_secs_f64() * 1e3;
        let error = out.as_ref().err().map(|e| e.to_string());
        let step = Step { name: name.to_owned(), ok: error.is_none(), error, millis };
        (self.observe)(Event::Step(&step));
        self.steps.push(step);
        out.ok()
    }

    fn check(&mut self, check: Check) {
        (self.observe)(Event::Check(&check));
        self.checks.push(check);
    }

    fn num(&mut self, id: String, q: Quantity, expected: f64, measured: f64) {
        let c = Check::numeric(id, q, self.f.budget.compare(q, expected, measured));
        self.check(c);
    }

    fn propose(
        &mut self,
        doc: &crate::part::PartDocument,
        rev: u64,
        edit: &Edit,
        label: &str,
    ) -> Option<crate::part::Proposal> {
        match doc.propose(rev, edit) {
            Ok(p) => Some(p),
            Err(e) => {
                self.check(Check::flag(format!("{label}.propose"), false, json!(e.to_string())));
                None
            }
        }
    }

    /// Outer prism minus the through cutter.
    fn regenerate(&mut self, label: &str, s: &PartState) -> Option<ShapeKey> {
        let base_z = s.input().base_z_mm;
        let cutter_z = s.input().cutter_z_mm.0;
        let body = self.step(&format!("{label}.prism"), |k| k.prism(&s.outer, base_z, s.depth))?;
        let tool = self.step(&format!("{label}.cutter"), |k| k.prism(&s.opening, cutter_z, s.cutter_depth))?;
        let cut = self.step(&format!("{label}.cut"), |k| k.cut(body, tool));
        self.k.release(body);
        self.k.release(tool);
        cut
    }

    fn check_solid(&mut self, label: &str, shape: ShapeKey, volume: f64, bbox: Option<Bounds>) {
        if let Some(v) = self.step(&format!("{label}.validate"), |k| k.validate(shape)) {
            self.check(Check::flag(
                format!("{label}.single_closed_solid"),
                v.is_single_closed_solid(),
                json!(v_json(&v)),
            ));
        }
        if let Some(m) = self.step(&format!("{label}.mass"), |k| k.mass(shape)) {
            self.num(format!("{label}.volume"), Quantity::Volume, volume, m.volume_mm3);
        }
        if let Some(want) = bbox
            && let Some(b) = self.step(&format!("{label}.bounds"), |k| k.bounds(shape))
        {
            for (i, axis) in AXES.iter().enumerate() {
                self.num(format!("{label}.bbox.min.{axis}"), Quantity::Length, want.min[i], b.min[i]);
                self.num(format!("{label}.bbox.max.{axis}"), Quantity::Length, want.max[i], b.max[i]);
            }
        }
    }

    /// The arc must survive as analytic circles (top and bottom edges).
    fn check_arc_edges(&mut self, label: &str, shape: ShapeKey) {
        let r = self.f.section.outer_arc_radius_mm;
        let tol = self.f.budget.linear_mm();
        if let Some(edges) = self.step(&format!("{label}.edges"), |k| k.edges(shape)) {
            let n = edges
                .iter()
                .filter(|e| e.kind == CurveKind::Circle && e.radius.is_some_and(|er| (er - r).abs() <= tol))
                .count();
            self.check(Check::equal(format!("{label}.circle_edges_r{r}"), 2, n));
        }
    }

    fn check_section(&mut self, label: &str, shape: ShapeKey, net_area: f64) {
        let spec = self.f.section.clone();
        let plane = SectionPlane { origin: [0.0, 0.0, spec.z_mm], normal: [0.0, 0.0, 1.0] };
        let Some(loops) = self.step(&format!("{label}.section"), |k| k.section(shape, &plane)) else { return };
        self.check(Check::equal(format!("{label}.section.loops"), spec.loops, loops.len()));
        self.check(Check::equal(format!("{label}.section.all_closed"), true, loops.iter().all(|l| l.closed)));
        let xy = |p: [f64; 3]| DVec2::new(p[0], p[1]);
        let areas: Vec<Option<f64>> = loops
            .iter()
            .map(|l| {
                let edges: Vec<_> = l
                    .edges
                    .iter()
                    .map(|e| (e.kind == CurveKind::Circle, xy(e.start), xy(e.mid), xy(e.end), e.radius))
                    .collect();
                loop_signed_area(&edges)
            })
            .collect();
        if areas.iter().any(Option::is_none) || areas.is_empty() {
            self.check(Check::flag(
                format!("{label}.section.integrable"),
                false,
                json!("loop with a curve that cannot be integrated"),
            ));
            return;
        }
        let abs: Vec<f64> = areas.iter().map(|a| a.unwrap().abs()).collect();
        let outer = (0..abs.len()).max_by(|&a, &b| abs[a].total_cmp(&abs[b])).unwrap();
        let net = abs[outer] - abs.iter().enumerate().filter(|&(i, _)| i != outer).map(|(_, a)| a).sum::<f64>();
        self.num(format!("{label}.section.net_area"), Quantity::Area, net_area, net);
        let tol = self.f.budget.linear_mm();
        let arcs = loops[outer]
            .edges
            .iter()
            .filter(|e| {
                e.kind == CurveKind::Circle && e.radius.is_some_and(|r| (r - spec.outer_arc_radius_mm).abs() <= tol)
            })
            .count();
        self.check(Check::equal(format!("{label}.section.outer_arcs"), 1, arcs));
    }

    fn exchange(&mut self, part: ShapeKey, unit: LengthUnit, scratch: &Path) {
        let f = self.f;
        let label = format!("step.{}", unit.symbol());
        let path = scratch.join(format!("{}-{}.step", f.name, unit.symbol()));
        if self.step(&format!("{label}.write"), |k| k.write_step(part, &path, unit)).is_none() {
            return;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let schema = file_schema(&text);
        self.check(Check::flag(format!("{label}.schema"), schema.contains(&f.step_schema_contains), json!(schema)));
        let Some(read) = self.step(&format!("{label}.read"), |k| k.read_step(&path)) else { return };
        let found = read.file_length_units.clone();
        self.check(Check::flag(
            format!("{label}.file_unit"),
            found.iter().any(|n| unit_matches(unit, n)),
            json!(found),
        ));
        self.check_solid(&label, read.shape, f.expected.volume_mm3, Some(f.expected.bbox));
        self.check_arc_edges(&label, read.shape);

        // Second round trip: write what was read, read it again, compare.
        let path2 = scratch.join(format!("{}-{}-rt2.step", f.name, unit.symbol()));
        let label2 = format!("{label}.rt2");
        if self.step(&format!("{label2}.write"), |k| k.write_step(read.shape, &path2, LengthUnit::Millimetre)).is_some()
            && let Some(again) = self.step(&format!("{label2}.read"), |k| k.read_step(&path2))
        {
            self.check_solid(&label2, again.shape, f.expected.volume_mm3, Some(f.expected.bbox));
            self.check_arc_edges(&label2, again.shape);
            self.k.release(again.shape);
        }
        self.k.release(read.shape);
    }

    fn georef(&mut self) {
        let g = &self.f.georef;
        let map = g.conversion.local_to_map(g.local_point_mm);
        let to_mm = g.conversion.map_unit.mm_per_unit();
        for i in 0..3 {
            self.num(
                format!("georef.{}", ["eastings", "northings", "height"][i]),
                Quantity::Length,
                g.expected_map[i] * to_mm,
                map[i] * to_mm,
            );
        }
    }
}

fn v_json(v: &ludwig_geometry::kernel::Validity) -> serde_json::Value {
    json!({"valid": v.valid, "solids": v.solids, "shells": v.shells, "closed_shells": v.closed_shells,
           "faces": v.faces, "edges": v.edges, "vertices": v.vertices})
}

fn corners(b: &Bounds) -> [DVec3; 8] {
    let (lo, hi) = (DVec3::from_array(b.min), DVec3::from_array(b.max));
    std::array::from_fn(|i| {
        DVec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    })
}

fn enclosing(points: &[DVec3]) -> Bounds {
    let lo = points.iter().copied().reduce(DVec3::min).unwrap();
    let hi = points.iter().copied().reduce(DVec3::max).unwrap();
    Bounds { min: lo.to_array(), max: hi.to_array() }
}

/// The `FILE_SCHEMA` header entry, which may span lines.
fn file_schema(step: &str) -> String {
    let Some(at) = step.find("FILE_SCHEMA") else { return String::new() };
    let rest = &step[at..];
    let end = rest.find(';').map_or(rest.len(), |i| i + 1);
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a unit name a STEP reader reports denotes `unit`.
fn unit_matches(unit: LengthUnit, name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    match unit {
        LengthUnit::Millimetre => matches!(n.as_str(), "mm" | "millimetre" | "millimeter" | ".milli.metre."),
        LengthUnit::Metre => matches!(n.as_str(), "m" | "metre" | "meter" | ".metre."),
        LengthUnit::Centimetre => matches!(n.as_str(), "cm" | "centimetre" | "centimeter"),
        LengthUnit::Inch => matches!(n.as_str(), "in" | "inch"),
        LengthUnit::Foot => matches!(n.as_str(), "ft" | "foot"),
    }
}
