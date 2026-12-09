//! The machine-readable qualification report (`ludwig.report/1`).

use ludwig_geometry::budget::{Comparison, Quantity};
use ludwig_geometry::kernel::BackendInfo;
use serde::Serialize;
use serde_json::{Value, json};

pub const SCHEMA: &str = "ludwig.report/1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Every check passed on a backend whose results may qualify a kernel.
    Pass,
    /// Every check passed, but the backend is a test double or otherwise not qualifying.
    PassNotQualifying,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct Backend {
    pub name: String,
    pub kernel_version: String,
    pub package: String,
    pub qualifies: bool,
}

impl From<BackendInfo> for Backend {
    fn from(b: BackendInfo) -> Self {
        Self { name: b.name, kernel_version: b.kernel_version, package: b.package, qualifies: b.qualifies }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub name: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub millis: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub id: String,
    pub kind: &'static str,
    pub expected: Value,
    pub measured: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<f64>,
    pub pass: bool,
}

impl Check {
    pub fn numeric(id: impl Into<String>, quantity: Quantity, c: Comparison) -> Self {
        let kind = match quantity {
            Quantity::Length => "length_mm",
            Quantity::Area => "area_mm2",
            Quantity::Volume => "volume_mm3",
        };
        Self {
            id: id.into(),
            kind,
            expected: json!(c.expected),
            measured: json!(c.measured),
            delta: Some(c.delta),
            allowed: Some(c.allowed),
            pass: c.pass,
        }
    }

    pub fn equal<T: Serialize + PartialEq>(id: impl Into<String>, expected: T, measured: T) -> Self {
        let pass = expected == measured;
        Self {
            id: id.into(),
            kind: "equal",
            expected: json!(expected),
            measured: json!(measured),
            delta: None,
            allowed: None,
            pass,
        }
    }

    pub fn flag(id: impl Into<String>, measured: bool, detail: Value) -> Self {
        Self {
            id: id.into(),
            kind: "flag",
            expected: json!(true),
            measured: detail,
            delta: None,
            allowed: None,
            pass: measured,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub fixture: String,
    pub backend: Backend,
    pub verdict: Verdict,
    pub checks_total: usize,
    pub checks_failed: usize,
    pub steps: Vec<Step>,
    pub checks: Vec<Check>,
}

impl Report {
    pub fn new(fixture: String, backend: Backend, steps: Vec<Step>, checks: Vec<Check>) -> Self {
        let failed = checks.iter().filter(|c| !c.pass).count() + steps.iter().filter(|s| !s.ok).count();
        let verdict = match (failed, backend.qualifies) {
            (0, true) => Verdict::Pass,
            (0, false) => Verdict::PassNotQualifying,
            _ => Verdict::Fail,
        };
        Self {
            schema: SCHEMA,
            fixture,
            backend,
            verdict,
            checks_total: checks.len(),
            checks_failed: checks.iter().filter(|c| !c.pass).count(),
            steps,
            checks,
        }
    }

    pub fn failures(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|c| !c.pass)
    }
}
