//! The typed fixture schema (`ludwig.fixture/1`) and its validation.
//!
//! Parsing is strict: unknown keys, a length unit other than millimetres,
//! non-finite or non-positive expected values, inconsistent counts and an
//! expected outer area that disagrees with the profile are all refused before
//! any kernel runs.

use std::fmt;
use std::path::Path;

use ludwig_geometry::budget::{AcceptanceBudget, Quantity};
use ludwig_geometry::georef::MapConversion;
use ludwig_geometry::kernel::Bounds;
use ludwig_geometry::profile::Segment;
use ludwig_geometry::units::LengthUnit;
use ludwig_geometry::{DVec2, DVec3};
use serde::Deserialize;

use crate::part::{Edit, PartDocument, PartInput, PartState, Policy};

pub const SCHEMA: &str = "ludwig.fixture/1";

#[derive(Debug, Clone, PartialEq)]
pub struct FixtureError(pub String);

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "fixture: {}", self.0)
    }
}

impl std::error::Error for FixtureError {}

fn err<T>(msg: impl Into<String>) -> Result<T, FixtureError> {
    Err(FixtureError(msg.into()))
}

// ---- wire format -------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureDto {
    schema: String,
    name: String,
    length_unit: String,
    budget: BudgetDto,
    policy: PolicyDto,
    part: PartDto,
    occurrences: OccurrencesDto,
    edit: WidthEditDto,
    section: SectionDto,
    expected: ExpectedDto,
    exchange: ExchangeDto,
    georef: GeorefDto,
    counts: CountsDto,
    failure_cases: Vec<FailureCaseDto>,
    valid_cases: Vec<ValidCaseDto>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BudgetDto {
    linear_mm: f64,
    relative: f64,
    area_floor_mm2: f64,
    volume_floor_mm3: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyDto {
    coincidence_tol_mm: f64,
    near_coincident_reject_band_mm: f64,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct SegmentDto {
    id: String,
    curve: CurveDto,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum CurveDto {
    Line { from: [f64; 2], to: [f64; 2] },
    Arc { from: [f64; 2], to: [f64; 2], center: [f64; 2], radius: f64, ccw: bool },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RectDto {
    min: [f64; 2],
    max: [f64; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartDto {
    outer: Vec<SegmentDto>,
    base_z_mm: f64,
    depth_mm: f64,
    opening: RectDto,
    cutter_z_mm: [f64; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OccurrencesDto {
    count: usize,
    columns: usize,
    rows: usize,
    pitch_mm: [f64; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WidthEditDto {
    opening_width_mm: f64,
    about_x_mm: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionDto {
    z_mm: f64,
    loops: usize,
    outer_arc_radius_mm: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedDto {
    outer_area_mm2: f64,
    net_area_mm2: f64,
    volume_mm3: f64,
    bbox_mm: BoxDto,
    edited_net_area_mm2: f64,
    edited_volume_mm3: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxDto {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExchangeDto {
    schema_contains: String,
    write_units: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeorefDto {
    crs: String,
    local_unit: String,
    map_unit: String,
    eastings: f64,
    northings: f64,
    orthogonal_height: f64,
    x_axis_abscissa: f64,
    x_axis_ordinate: f64,
    scale: f64,
    local_point_mm: [f64; 3],
    expected_map: [f64; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountsDto {
    failure_cases: usize,
    valid_cases: usize,
}

/// A number in an edit. JSON has no NaN or infinity, so failure cases spell
/// them as the strings `"nan"`, `"inf"` and `"-inf"`.
#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum NumberDto {
    Num(f64),
    Text(SpecialNumber),
}

#[derive(Deserialize, Clone, Copy)]
enum SpecialNumber {
    #[serde(rename = "nan")]
    Nan,
    #[serde(rename = "inf")]
    Inf,
    #[serde(rename = "-inf")]
    NegInf,
}

impl NumberDto {
    fn value(self) -> f64 {
        match self {
            Self::Num(v) => v,
            Self::Text(SpecialNumber::Nan) => f64::NAN,
            Self::Text(SpecialNumber::Inf) => f64::INFINITY,
            Self::Text(SpecialNumber::NegInf) => f64::NEG_INFINITY,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[expect(clippy::enum_variant_names, reason = "variant names are the fixture's JSON keys")]
enum EditDto {
    SetOuter {
        segments: Vec<SegmentDto>,
    },
    SetOpening {
        min: [NumberDto; 2],
        max: [NumberDto; 2],
    },
    SetOpeningWidth {
        width_mm: NumberDto,
        about_x_mm: NumberDto,
    },
    SetDepth {
        depth_mm: NumberDto,
    },
    SetOccurrence {
        index: usize,
        x_axis: [NumberDto; 3],
        y_axis: [NumberDto; 3],
        z_axis: [NumberDto; 3],
        origin: [NumberDto; 3],
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FailureCaseDto {
    id: String,
    edit: EditDto,
    expect_error: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ValidCaseDto {
    id: String,
    edit: EditDto,
    net_area_mm2: f64,
    volume_mm3: f64,
}

// ---- validated fixture -------------------------------------------------

#[derive(Debug, Clone)]
pub struct SectionSpec {
    pub z_mm: f64,
    pub loops: usize,
    pub outer_arc_radius_mm: f64,
}

#[derive(Debug, Clone)]
pub struct Expected {
    pub outer_area_mm2: f64,
    pub net_area_mm2: f64,
    pub volume_mm3: f64,
    pub bbox: Bounds,
    pub edited_net_area_mm2: f64,
    pub edited_volume_mm3: f64,
}

#[derive(Debug, Clone)]
pub struct GeorefSpec {
    pub conversion: MapConversion,
    pub local_point_mm: DVec3,
    pub expected_map: DVec3,
}

#[derive(Debug, Clone)]
pub struct FailureCase {
    pub id: String,
    pub edit: Edit,
    pub expect_error: String,
}

#[derive(Debug, Clone)]
pub struct ValidCase {
    pub id: String,
    pub edit: Edit,
    pub net_area_mm2: f64,
    pub volume_mm3: f64,
}

#[derive(Debug, Clone)]
pub struct Fixture {
    pub name: String,
    pub budget: AcceptanceBudget,
    pub policy: Policy,
    pub initial: PartState,
    pub width_edit: Edit,
    pub section: SectionSpec,
    pub expected: Expected,
    pub step_schema_contains: String,
    pub step_write_units: Vec<LengthUnit>,
    pub georef: GeorefSpec,
    pub failure_cases: Vec<FailureCase>,
    pub valid_cases: Vec<ValidCase>,
}

impl Fixture {
    pub fn load(path: &Path) -> Result<Self, FixtureError> {
        let text = std::fs::read_to_string(path).map_err(|e| FixtureError(format!("{}: {e}", path.display())))?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, FixtureError> {
        let dto: FixtureDto = serde_json::from_str(text).map_err(|e| FixtureError(e.to_string()))?;
        dto.validate()
    }

    pub fn document(&self) -> PartDocument {
        PartDocument::new(self.initial.clone(), self.policy)
    }
}

/// How far a segment's ends may be off its radius, mm.
const SEGMENT_MM: f64 = 1e-3;

fn v2(a: [f64; 2]) -> DVec2 {
    DVec2::new(a[0], a[1])
}

fn n2(a: [NumberDto; 2]) -> DVec2 {
    DVec2::new(a[0].value(), a[1].value())
}

fn n3(a: [NumberDto; 3]) -> DVec3 {
    DVec3::new(a[0].value(), a[1].value(), a[2].value())
}

fn segments(dto: &[SegmentDto]) -> Result<Vec<Segment>, FixtureError> {
    dto.iter()
        .map(|s| {
            let id = s.id.clone();
            let made = match s.curve {
                CurveDto::Line { from, to } => Segment::line(id, v2(from), v2(to), SEGMENT_MM),
                CurveDto::Arc { from, to, center, radius, ccw } => {
                    let off = v2(from).distance(v2(center)) - radius;
                    if off.abs() > SEGMENT_MM {
                        return err(format!("segment {id}: its start is {off} mm off its radius"));
                    }
                    Segment::arc(id, [v2(from), v2(to)], v2(center), ccw, SEGMENT_MM)
                }
            };
            made.map_err(|e| FixtureError(format!("part: {e}")))
        })
        .collect()
}

fn edit(dto: EditDto) -> Result<Edit, FixtureError> {
    Ok(match dto {
        EditDto::SetOuter { segments: s } => Edit::SetOuter(segments(&s)?),
        EditDto::SetOpening { min, max } => Edit::SetOpening { min: n2(min), max: n2(max) },
        EditDto::SetOpeningWidth { width_mm, about_x_mm } => {
            Edit::SetOpeningWidth { width_mm: width_mm.value(), about_x_mm: about_x_mm.value() }
        }
        EditDto::SetDepth { depth_mm } => Edit::SetDepth { depth_mm: depth_mm.value() },
        EditDto::SetOccurrence { index, x_axis, y_axis, z_axis, origin } => {
            Edit::SetOccurrence { index, axes: [n3(x_axis), n3(y_axis), n3(z_axis)], origin: n3(origin) }
        }
    })
}

fn expected_value(field: &str, v: f64) -> Result<f64, FixtureError> {
    if v.is_finite() && v > 0.0 { Ok(v) } else { err(format!("expected {field} must be finite and > 0, got {v}")) }
}

fn unit(field: &str, symbol: &str) -> Result<LengthUnit, FixtureError> {
    LengthUnit::from_symbol(symbol).ok_or_else(|| FixtureError(format!("{field}: unknown unit {symbol:?}")))
}

/// The part's outline and opening, and where it stands: in rows and columns, unturned.
fn part(p: &PartDto, o: &OccurrencesDto) -> Result<PartInput, FixtureError> {
    if o.count != o.columns * o.rows {
        return err(format!("occurrences.count {} != columns {} × rows {}", o.count, o.columns, o.rows));
    }
    let pitch = [expected_value("pitch_mm.x", o.pitch_mm[0])?, expected_value("pitch_mm.y", o.pitch_mm[1])?];
    let identity = [DVec3::X, DVec3::Y, DVec3::Z];
    let occurrences = (0..o.rows)
        .flat_map(|r| (0..o.columns).map(move |c| (c, r)))
        .map(|(c, r)| (identity, DVec3::new(c as f64 * pitch[0], r as f64 * pitch[1], 0.0)))
        .collect();

    Ok(PartInput {
        outer: segments(&p.outer)?,
        base_z_mm: p.base_z_mm,
        depth_mm: p.depth_mm,
        opening_min: v2(p.opening.min),
        opening_max: v2(p.opening.max),
        cutter_z_mm: (p.cutter_z_mm[0], p.cutter_z_mm[1]),
        occurrences,
    })
}

/// The stated results; those of the profile must agree with the profile they describe.
fn expected(e: &ExpectedDto, budget: &AcceptanceBudget, initial: &PartState) -> Result<Expected, FixtureError> {
    let bbox = Bounds { min: e.bbox_mm.min, max: e.bbox_mm.max };
    if bbox.min.iter().chain(&bbox.max).any(|v| !v.is_finite()) || (0..3).any(|i| bbox.max[i] <= bbox.min[i]) {
        return err("expected.bbox_mm must be finite with max > min");
    }
    let expected = Expected {
        outer_area_mm2: expected_value("outer_area_mm2", e.outer_area_mm2)?,
        net_area_mm2: expected_value("net_area_mm2", e.net_area_mm2)?,
        volume_mm3: expected_value("volume_mm3", e.volume_mm3)?,
        bbox,
        edited_net_area_mm2: expected_value("edited_net_area_mm2", e.edited_net_area_mm2)?,
        edited_volume_mm3: expected_value("edited_volume_mm3", e.edited_volume_mm3)?,
    };
    // The stated oracle must agree with the profile it describes.
    let oracle = budget.compare(Quantity::Area, expected.outer_area_mm2, initial.outer.area());
    if !oracle.pass {
        return err(format!(
            "expected.outer_area_mm2 {} disagrees with the profile area {} beyond budget",
            expected.outer_area_mm2, oracle.measured
        ));
    }
    let net = initial.outer.area() - initial.opening.area();
    let stated = budget.compare(Quantity::Area, expected.net_area_mm2, net);
    if !stated.pass {
        return err(format!("expected.net_area_mm2 {} disagrees with the profiles ({net})", expected.net_area_mm2));
    }
    Ok(expected)
}

fn georef(g: &GeorefDto) -> Result<GeorefSpec, FixtureError> {
    let conversion = MapConversion::new(
        g.crs.clone(),
        unit("georef.local_unit", &g.local_unit)?,
        unit("georef.map_unit", &g.map_unit)?,
        g.eastings,
        g.northings,
        g.orthogonal_height,
        g.x_axis_abscissa,
        g.x_axis_ordinate,
        g.scale,
    )
    .map_err(|e| FixtureError(format!("georef: {e}")))?;
    Ok(GeorefSpec {
        conversion,
        local_point_mm: DVec3::from_array(g.local_point_mm),
        expected_map: DVec3::from_array(g.expected_map),
    })
}

impl FixtureDto {
    fn validate(self) -> Result<Fixture, FixtureError> {
        if self.schema != SCHEMA {
            return err(format!("schema {:?}, expected {SCHEMA:?}", self.schema));
        }
        if self.length_unit != "mm" {
            return err(format!("length_unit {:?}: fixtures are stated in mm", self.length_unit));
        }
        let b = &self.budget;
        let budget = AcceptanceBudget::new(b.linear_mm, b.relative, b.area_floor_mm2, b.volume_floor_mm3)
            .map_err(|e| FixtureError(format!("budget: {}", e.0)))?;
        let policy = Policy {
            coincidence_tol_mm: expected_value("policy.coincidence_tol_mm", self.policy.coincidence_tol_mm)?,
            near_coincident_reject_band_mm: expected_value(
                "policy.near_coincident_reject_band_mm",
                self.policy.near_coincident_reject_band_mm,
            )?,
        };

        let input = part(&self.part, &self.occurrences)?;
        let initial = PartState::build(input, &policy).map_err(|e| FixtureError(format!("part: {e}")))?;
        let expected = expected(&self.expected, &budget, &initial)?;
        let s = &self.section;
        let section = SectionSpec {
            z_mm: s.z_mm,
            loops: s.loops,
            outer_arc_radius_mm: expected_value("section.outer_arc_radius_mm", s.outer_arc_radius_mm)?,
        };
        if !s.z_mm.is_finite() || s.loops == 0 {
            return err("section: z_mm must be finite and loops > 0");
        }

        let x = &self.exchange;
        if x.write_units.is_empty() {
            return err("exchange.write_units is empty");
        }
        let step_write_units =
            x.write_units.iter().map(|u| unit("exchange.write_units", u)).collect::<Result<Vec<_>, _>>()?;

        let georef = georef(&self.georef)?;
        if self.counts.failure_cases != self.failure_cases.len() || self.counts.valid_cases != self.valid_cases.len() {
            return err(format!(
                "counts say {} failure and {} valid cases, fixture has {} and {}",
                self.counts.failure_cases,
                self.counts.valid_cases,
                self.failure_cases.len(),
                self.valid_cases.len()
            ));
        }
        let failure_cases = self
            .failure_cases
            .into_iter()
            .map(|c| Ok(FailureCase { id: c.id, edit: edit(c.edit)?, expect_error: c.expect_error }))
            .collect::<Result<Vec<_>, FixtureError>>()?;
        let valid_cases = self
            .valid_cases
            .into_iter()
            .map(|c| {
                Ok(ValidCase {
                    net_area_mm2: expected_value(&format!("{}.net_area_mm2", c.id), c.net_area_mm2)?,
                    volume_mm3: expected_value(&format!("{}.volume_mm3", c.id), c.volume_mm3)?,
                    id: c.id,
                    edit: edit(c.edit)?,
                })
            })
            .collect::<Result<Vec<_>, FixtureError>>()?;

        Ok(Fixture {
            name: self.name,
            budget,
            policy,
            initial,
            width_edit: Edit::SetOpeningWidth {
                width_mm: self.edit.opening_width_mm,
                about_x_mm: self.edit.about_x_mm,
            },
            section,
            expected,
            step_schema_contains: x.schema_contains.clone(),
            step_write_units,
            georef,
            failure_cases,
            valid_cases,
        })
    }
}

/// The repository fixture, located from this crate rather than the working directory.
pub fn default_fixture_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/modeling/frame-detail.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> String {
        std::fs::read_to_string(default_fixture_path()).unwrap()
    }

    fn rejects(from: &str, to: &str) -> String {
        let t = text();
        assert!(t.contains(from), "test setup: {from:?} not in fixture");
        Fixture::parse(&t.replacen(from, to, 1)).unwrap_err().0
    }

    #[test]
    fn repository_fixture_loads() {
        let f = Fixture::load(&default_fixture_path()).unwrap();
        assert_eq!(f.initial.occurrences.len(), 6);
        assert_eq!(f.failure_cases.len(), 6);
        assert!((f.initial.outer.area() - 1_861_486.878491).abs() < 1e-5);
    }

    #[test]
    fn refuses_bad_fixtures() {
        assert!(rejects("\"length_unit\": \"mm\"", "\"length_unit\": \"m\"").contains("length_unit"));
        assert!(rejects("\"depth_mm\": 90", "\"depth_m\": 90").contains("unknown field"));
        assert!(
            rejects(
                "\"left\", \"curve\": { \"line\": { \"from\": [0, 1450], \"to\": [0, 0] } }",
                "\"left\", \"curve\": { \"line\": { \"from\": [0, 1450] } }"
            )
            .contains("missing field")
        );
        assert!(rejects("\"volume_mm3\": 63457819.064210", "\"volume_mm3\": -1").contains("volume_mm3"));
        assert!(rejects("\"outer_area_mm2\": 1861486.878491", "\"outer_area_mm2\": 1861500").contains("outer_area"));
        assert!(rejects("\"count\": 6", "\"count\": 5").contains("occurrences.count"));
        assert!(rejects("\"failure_cases\": 6", "\"failure_cases\": 5").contains("counts"));
        assert!(
            rejects("\"write_units\": [\"mm\", \"m\"]", "\"write_units\": [\"mm\", \"furlong\"]")
                .contains("unknown unit")
        );
    }
}
