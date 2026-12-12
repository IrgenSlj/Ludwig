//! Tagged values read as flat records. The file format and the commands write a tagged choice as one object with
//! its tag beside its fields (`{"kind": "line", "vertices": […]}`). Read straight into an enum, that shape makes the
//! parser buffer every object and decode it a second time; read into one record holding every field any choice
//! takes, it is decoded once and then checked into the enum. The written shape is the same either way.

use serde::Deserialize;

use crate::V2;
use crate::fill::Pattern;
use crate::frame::{Frame, V3};
use crate::model::{Anchor, Body, Fill, Guide, Hole, Line, Note, Pressure, Sample, Sticky, Stroke};

/// A choice came without a field it needs.
#[derive(Debug)]
pub struct Missing(pub &'static str);

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "missing field `{}`", self.0)
    }
}

/// The field, or the error naming it.
pub fn need<T>(v: Option<T>, field: &'static str) -> Result<T, Missing> {
    v.ok_or(Missing(field))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum BodyKind {
    Stroke,
    Line,
    Fill,
    Note,
}

#[derive(Deserialize)]
pub struct BodyRecord {
    kind: BodyKind,
    scale: Option<f64>,
    pressure: Option<Pressure>,
    samples: Option<Vec<Sample>>,
    guide: Option<Guide>,
    vertices: Option<Vec<V2>>,
    closed: Option<bool>,
    pattern: Option<Pattern>,
    boundary: Option<Vec<V2>>,
    holes: Option<Vec<Vec<V2>>>,
    text: Option<String>,
    at: Option<V2>,
    em: Option<f64>,
    extent: Option<V2>,
    sticky: Option<Sticky>,
}

impl TryFrom<BodyRecord> for Body {
    type Error = Missing;

    fn try_from(r: BodyRecord) -> Result<Body, Missing> {
        let scale = || need(r.scale, "scale");
        Ok(match r.kind {
            BodyKind::Stroke => Body::Stroke(Stroke {
                pressure: need(r.pressure, "pressure")?,
                scale: scale()?,
                samples: need(r.samples, "samples")?,
                guide: r.guide.unwrap_or_default(),
            }),
            BodyKind::Line => Body::Line(Line {
                vertices: need(r.vertices, "vertices")?,
                closed: r.closed.unwrap_or(false),
                scale: scale()?,
            }),
            BodyKind::Fill => Body::Fill(Fill {
                pattern: need(r.pattern, "pattern")?,
                boundary: need(r.boundary, "boundary")?,
                holes: r.holes.unwrap_or_default(),
                scale: scale()?,
            }),
            BodyKind::Note => Body::Note(Note {
                text: need(r.text, "text")?,
                at: need(r.at, "at")?,
                em: need(r.em, "em")?,
                extent: need(r.extent, "extent")?,
                sticky: r.sticky,
            }),
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum GuideBy {
    Hand,
    Ruler,
    Compass,
    Template,
}

#[derive(Deserialize)]
pub struct GuideRecord {
    by: GuideBy,
    a: Option<V2>,
    b: Option<V2>,
    centre: Option<V2>,
    radius: Option<f64>,
    hole: Option<Hole>,
    axis: Option<V2>,
    size: Option<V2>,
}

impl TryFrom<GuideRecord> for Guide {
    type Error = Missing;

    fn try_from(r: GuideRecord) -> Result<Guide, Missing> {
        Ok(match r.by {
            GuideBy::Hand => Guide::Hand,
            GuideBy::Ruler => Guide::Ruler { a: need(r.a, "a")?, b: need(r.b, "b")? },
            GuideBy::Compass => Guide::Compass { centre: need(r.centre, "centre")?, radius: need(r.radius, "radius")? },
            GuideBy::Template => Guide::Template {
                hole: need(r.hole, "hole")?,
                centre: need(r.centre, "centre")?,
                axis: need(r.axis, "axis")?,
                size: need(r.size, "size")?,
            },
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FrameKind {
    Plane,
    Camera,
}

#[derive(Deserialize)]
pub struct FrameRecord {
    kind: FrameKind,
    origin: Option<V3>,
    u: Option<V3>,
    v: Option<V3>,
    eye: Option<V3>,
    forward: Option<V3>,
    up: Option<V3>,
    half_height: Option<f64>,
}

impl TryFrom<FrameRecord> for Frame {
    type Error = Missing;

    fn try_from(r: FrameRecord) -> Result<Frame, Missing> {
        Ok(match r.kind {
            FrameKind::Plane => {
                Frame::Plane { origin: need(r.origin, "origin")?, u: need(r.u, "u")?, v: need(r.v, "v")? }
            }
            FrameKind::Camera => Frame::Camera {
                eye: need(r.eye, "eye")?,
                forward: need(r.forward, "forward")?,
                up: need(r.up, "up")?,
                half_height: need(r.half_height, "half_height")?,
            },
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AnchorOn {
    Page,
    View,
    DrawingSheet,
    Table,
}

#[derive(Deserialize)]
pub struct AnchorRecord {
    on: AnchorOn,
    scale: Option<f64>,
    view: Option<String>,
    frame: Option<Frame>,
    sheet: Option<String>,
    table: Option<String>,
    cells: Option<String>,
}

impl TryFrom<AnchorRecord> for Anchor {
    type Error = Missing;

    fn try_from(r: AnchorRecord) -> Result<Anchor, Missing> {
        Ok(match r.on {
            AnchorOn::Page => Anchor::Page { scale: r.scale },
            AnchorOn::View => Anchor::View { view: need(r.view, "view")?, frame: need(r.frame, "frame")? },
            AnchorOn::DrawingSheet => Anchor::DrawingSheet { sheet: need(r.sheet, "sheet")? },
            AnchorOn::Table => Anchor::Table { table: need(r.table, "table")?, cells: need(r.cells, "cells")? },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    fn again<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(v: T) {
        let text = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<T>(&text).unwrap(), v, "{text}");
    }

    #[test]
    fn every_choice_reads_back_as_written() {
        let p = |x, y| V2::new(x, y);
        again(Guide::Hand);
        again(Guide::Ruler { a: p(0.0, 0.0), b: p(1.0, 2.0) });
        again(Guide::Compass { centre: p(3.0, 4.0), radius: 5.0 });
        again(Guide::Template { hole: Hole::Ellipse, centre: p(3.0, 4.0), axis: p(0.0, 1.0), size: p(12.0, 6.9) });
        again(Frame::plan(V3::new(1.0, 2.0, 3.0)));
        let cam = Frame::Camera {
            eye: V3::new(0.0, -5.0, 2.0),
            forward: V3::new(0.0, 1.0, 0.0),
            up: V3::new(0.0, 0.0, 1.0),
            half_height: 0.5,
        };
        again(cam);
        again(Anchor::PAGE);
        again(Anchor::Page { scale: Some(50.0) });
        again(Anchor::View { view: "plan".into(), frame: cam });
        again(Anchor::DrawingSheet { sheet: "A1".into() });
        again(Anchor::Table { table: "doors".into(), cells: "B2:C4".into() });
        again(Body::Line(Line { vertices: vec![p(0.0, 0.0), p(1.0, 0.0)], closed: true, scale: 0.5 }));
        again(Body::Note(Note {
            text: "a\nb".into(),
            at: p(1.0, 1.0),
            em: 4.0,
            extent: p(2.0, 2.6),
            sticky: Some(Sticky::Mint),
        }));
    }

    #[test]
    fn a_choice_without_its_field_is_refused() {
        let e = serde_json::from_str::<Guide>(r#"{"by":"ruler","a":[0,0]}"#).unwrap_err().to_string();
        assert!(e.contains("`b`"), "{e}");
        assert!(serde_json::from_str::<Body>(r#"{"kind":"line","scale":1}"#).is_err());
        assert!(serde_json::from_str::<Anchor>(r#"{"on":"nowhere"}"#).is_err());
    }
}
