//! Read-only operations over any Truck solid, whatever its curve and surface
//! types. Truck's STEP reader returns solids built from types it does not
//! export, so imported and modelled solids share this one trait object.

use std::collections::HashSet;

use ludwig_geometry::kernel::{CurveKind, EdgeInfo};
use serde::Serialize;
use truck_meshalgo::prelude::*;
use truck_stepio::out as step_out;
use truck_stepio::out::{DisplayByStep, StepCurve, StepLength, StepSurface};
use truck_topology::Solid;
use truck_topology::shell::ShellCondition;

/// Samples per edge for reported edge lengths.
const LENGTH_SAMPLES: usize = 512;

/// Topology counts of one solid.
pub(crate) struct Topology {
    pub shells: usize,
    pub closed: usize,
    pub faces: usize,
    pub edges: usize,
    pub vertices: usize,
}

pub(crate) trait Body {
    fn topology(&self) -> Topology;
    /// One triangle mesh per boundary shell, chord deviation within `tol` mm.
    fn meshes(&self, tol: f64) -> Vec<PolygonMesh>;
    fn edges(&self) -> Vec<EdgeInfo>;
    /// One polyline per edge, chord deviation within `tol` mm.
    fn edge_polylines(&self, tol: f64) -> Vec<Vec<Point3>>;
    fn step_text(&self) -> String;
}

impl<C, S> Body for Solid<Point3, C, S>
where
    C: PolylineableCurve + Invertible + Serialize + DisplayByStep + StepLength + StepCurve,
    S: MeshableSurface + DisplayByStep + StepLength + StepSurface,
{
    fn topology(&self) -> Topology {
        let shells = self.boundaries();
        Topology {
            shells: shells.len(),
            closed: shells.iter().filter(|s| s.shell_condition() == ShellCondition::Closed).count(),
            faces: self.face_iter().count(),
            edges: self.edge_iter().map(|e| e.id()).collect::<HashSet<_>>().len(),
            vertices: self.vertex_iter().map(|v| v.id()).collect::<HashSet<_>>().len(),
        }
    }

    fn meshes(&self, tol: f64) -> Vec<PolygonMesh> {
        self.boundaries().iter().map(|s| s.triangulation(tol).to_polygon()).collect()
    }

    fn edges(&self) -> Vec<EdgeInfo> {
        let mut seen = HashSet::new();
        self.edge_iter().filter(|e| seen.insert(e.id())).map(|e| edge_info(&e.oriented_curve())).collect()
    }

    fn edge_polylines(&self, tol: f64) -> Vec<Vec<Point3>> {
        let mut seen = HashSet::new();
        self.edge_iter()
            .filter(|e| seen.insert(e.id()))
            .map(|e| {
                let c = e.oriented_curve();
                c.parameter_division(c.range_tuple(), tol).1
            })
            .collect()
    }

    fn step_text(&self) -> String {
        let compressed = self.compress();
        step_out::CompleteStepDisplay::new(
            step_out::StepModel::from(&compressed),
            step_out::StepHeaderDescriptor { organization_system: "ludwig".into(), ..Default::default() },
        )
        .to_string()
    }
}

/// The curve's enum variant name, the only portable way to classify a curve
/// type the reader does not export.
fn kind<C: Serialize>(c: &C) -> CurveKind {
    let name = match serde_json::to_value(c) {
        Ok(serde_json::Value::Object(m)) if m.len() == 1 => m.keys().next().cloned().unwrap_or_default(),
        _ => "unknown".into(),
    };
    if name == "Line" { CurveKind::Line } else { CurveKind::Other(name.to_ascii_lowercase()) }
}

fn edge_info<C: ParametricCurve3D + BoundedCurve + Serialize>(c: &C) -> EdgeInfo {
    let (t0, t1) = c.range_tuple();
    let at = |i: usize| c.subs(t0 + (t1 - t0) * i as f64 / LENGTH_SAMPLES as f64);
    let arr = |p: Point3| [p.x, p.y, p.z];
    EdgeInfo {
        kind: kind(c),
        start: arr(at(0)),
        mid: arr(at(LENGTH_SAMPLES / 2)),
        end: arr(at(LENGTH_SAMPLES)),
        radius: None,
        center: None,
        length: (0..LENGTH_SAMPLES).map(|i| at(i).distance(at(i + 1))).sum(),
    }
}
