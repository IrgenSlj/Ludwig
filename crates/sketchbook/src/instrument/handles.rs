//! Instrument controls in local mm. The small crosses change where a control sits.
use crate::paint::{Geom, Part, Rgba, SELECT};
use crate::{Point2, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Move,
    Rotate,
}

impl Handle {
    pub const ALL: [Self; 2] = [Self::Move, Self::Rotate];
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Handles {
    pub move_at: Option<Point2>,
    pub rotate_at: Option<Point2>,
}

impl Handles {
    pub fn at(self, handle: Handle, grip: Point2, local_px: f64) -> Point2 {
        match handle {
            Handle::Move => self.move_at.unwrap_or(grip - Vec2::new(44.0 * local_px, 0.0)),
            Handle::Rotate => self.rotate_at.unwrap_or(grip),
        }
    }

    pub fn set(&mut self, handle: Handle, at: Point2) {
        let field = match handle {
            Handle::Move => &mut self.move_at,
            Handle::Rotate => &mut self.rotate_at,
        };
        *field = Some(at);
    }

    pub fn valid(self) -> Self {
        Self { move_at: self.move_at.filter(|p| p.is_finite()), rotate_at: self.rotate_at.filter(|p| p.is_finite()) }
    }
}

pub const MAIN_PX: f64 = 10.0;
pub const BADGE_PX: f64 = 8.0;

pub fn badge(p: Point2, px: f64) -> Point2 {
    p + Vec2::new(13.0 * px, 13.0 * px)
}

pub fn marks(handle: Handle, at: Point2, px: f64, editing: bool) -> [Part; 4] {
    let cross = |at, w| {
        let x = Vec2::new(w * px, 0.0);
        let y = Vec2::new(0.0, w * px);
        vec![[at - x, at + x], [at - y, at + y]]
    };
    let around = badge(at, px);
    let dot = |at, r, colour| Part { geom: Geom::Dots { at: vec![at], r: r * px }, colour };
    let line = |segs, colour| Part { geom: Geom::Lines { segs, width: 1.4 * px }, colour };
    let icon = match handle {
        Handle::Move => cross(at, 5.0),
        Handle::Rotate => {
            let at = |x, y| at + Vec2::new(x * px, y * px);
            vec![
                [at(5.0, 0.0), at(3.0, -4.0)],
                [at(3.0, -4.0), at(-2.0, -5.0)],
                [at(-2.0, -5.0), at(-5.0, -1.0)],
                [at(-5.0, -1.0), at(-4.0, 3.0)],
                [at(-4.0, 3.0), at(1.0, 5.0)],
                [at(1.0, 5.0), at(3.0, 2.0)],
                [at(3.0, 2.0), at(3.0, 6.0)],
                [at(3.0, 2.0), at(-1.0, 2.0)],
            ]
        }
    };
    let paper = Rgba(0xfafc_ffeb);
    let (main, ink) = if editing { (SELECT, paper) } else { (paper, SELECT) };
    [dot(at, MAIN_PX, main), line(icon, ink), dot(around, BADGE_PX * 0.75, paper), line(cross(around, 3.0), SELECT)]
}
