//! The display settings both programs read (L19): how the keys look and how large they are, overall and by kind,
//! when the keys rest and wake (B20), motion and contrast. One record with its defaults, each value kept within
//! its range; a program keeps it among its settings and hands it to its client, which draws by it. The manager
//! that edits it comes later.

/// Declares a choice: a unit enum with the ids it is stored by, in the order of `ALL`.
macro_rules! choice {
    ($(#[$m:meta])* $ty:ident { $($(#[$vm:meta])* $v:ident: $id:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $ty {
            #[default]
            $($(#[$vm])* $v),+
        }

        impl $ty {
            pub const ALL: &'static [Self] = &[$($ty::$v),+];
            /// The ids, in the order of `ALL`.
            pub const IDS: &'static [&'static str] = &[$($id),+];

            pub const fn id(self) -> &'static str {
                match self {
                    $($ty::$v => $id),+
                }
            }
        }
    };
}

choice! {
    /// How the keys are drawn. The mark on the file key keeps its red either way.
    Look { Colour: "colour", Mono: "mono" }
}

choice! {
    /// Whether the chrome moves: keys that rest fade, panels slide. `System` follows the system's setting.
    Motion { System: "system", Reduced: "reduced", Full: "full" }
}

choice! {
    /// The contrast of the keys' ink and the chrome's text. Reserved: `High` is listed and not yet drawn.
    Contrast { Normal: "normal", High: "high" }
}

choice! {
    /// How the bar under a drawing to scale looks; `None` leaves its key alone.
    Bar { Blocks: "blocks", Line: "line", None: "none" }
}

choice! {
    /// How long that bar is.
    BarLength { Medium: "medium", Short: "short", Long: "long" }
}

/// What the page shows beside the drawing, and plots with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The letters beside the keys.
    pub letters: bool,
    /// The instruments that lie on a sketch are plotted with it.
    pub plotted: bool,
    /// How quick the page is on this device, in a small window of numbers.
    pub speed: bool,
    pub bar: Bar,
    pub bar_length: BarLength,
}

/// The size of the keys: `all` scales every key, and each kind's own factor scales it on top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub all: f64,
    /// The file key, with the mark.
    pub file: f64,
    /// The group keys of the tools and what they open.
    pub tools: f64,
    /// The value keys: size, line, colour, pattern, paper.
    pub values: f64,
    /// The foot: history, layers, zoom, and the close key.
    pub foot: f64,
}

/// When the keys rest out of sight and come back (B20). A time of 0 never rests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    /// The file key rests this long after the last input of any kind, s, and is the first back on any input.
    pub idle_s: f64,
    /// The tool keys rest this long after the pointer was last near them, s.
    pub group_s: f64,
    /// The plain keys, under the tool keys (what the tool draws with, and the foot), rest this long after the
    /// pointer was last near them, s.
    pub plain_s: f64,
    /// How near the pointer comes to wake a group, in key widths.
    pub near: f64,
}

/// How the hand moves a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// How far a drag or a slide turns 3D, as so many times the usual.
    pub turn: f64,
}

/// The display settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Display {
    pub look: Look,
    pub scale: Scale,
    pub rest: Rest,
    pub motion: Motion,
    pub contrast: Contrast,
    pub shown: Shown,
    pub hand: Hand,
}

/// The range of each size factor.
pub const SCALE: (f64, f64) = (0.75, 1.5);
/// The range of the file key's rest, s, when it rests.
pub const IDLE_S: (f64, f64) = (3.0, 120.0);
/// The range of a group's rest, s, when it rests.
pub const GROUP_S: (f64, f64) = (2.0, 60.0);
/// The range of the wake distance, key widths.
pub const NEAR: (f64, f64) = (0.25, 4.0);
/// The range of how far a drag turns; 2 is as far as it went before V623.
pub const TURN: (f64, f64) = (0.25, 3.0);

impl Default for Shown {
    fn default() -> Self {
        Self { letters: true, plotted: true, speed: false, bar: Bar::Blocks, bar_length: BarLength::Medium }
    }
}

impl Default for Hand {
    fn default() -> Self {
        Self { turn: 1.0 }
    }
}

impl Default for Scale {
    fn default() -> Self {
        Self { all: 1.0, file: 1.0, tools: 1.0, values: 1.0, foot: 1.0 }
    }
}

impl Default for Rest {
    fn default() -> Self {
        Self { idle_s: 20.0, group_s: 12.0, plain_s: 10.0, near: 1.0 }
    }
}

impl Rest {
    /// The times as kept in the settings, a choice made before V129 as the same choice now: twice as long, and for
    /// the plain keys too, which every choice then left at 5 s. No choice of today is one of those four.
    pub fn renewed(self) -> Self {
        let (idle_s, group_s, plain_s) = match (self.idle_s, self.group_s, self.plain_s) {
            (5.0, 3.0, 5.0) => (10.0, 6.0, 6.0),
            (10.0, 6.0, 5.0) => (20.0, 12.0, 10.0),
            (30.0, 15.0, 5.0) => (60.0, 30.0, 30.0),
            (0.0, 0.0, 5.0) => (0.0, 0.0, 0.0),
            other => other,
        };
        Self { idle_s, group_s, plain_s, ..self }
    }
}

/// `v` if it lies in `range`, else `default`.
fn within(v: f64, (lo, hi): (f64, f64), default: f64) -> f64 {
    if (lo..=hi).contains(&v) { v } else { default }
}

/// A rest time: 0 (never), or within `range`; else `default`.
fn rest_time(v: f64, range: (f64, f64), default: f64) -> f64 {
    if v == 0.0 { 0.0 } else { within(v, range, default) }
}

impl Display {
    /// This record with every value out of its range set back to its default.
    pub fn valid(self) -> Self {
        let r = Rest::default();
        let f = |v| within(v, SCALE, 1.0);
        Self {
            scale: Scale {
                all: f(self.scale.all),
                file: f(self.scale.file),
                tools: f(self.scale.tools),
                values: f(self.scale.values),
                foot: f(self.scale.foot),
            },
            rest: Rest {
                idle_s: rest_time(self.rest.idle_s, IDLE_S, r.idle_s),
                group_s: rest_time(self.rest.group_s, GROUP_S, r.group_s),
                plain_s: rest_time(self.rest.plain_s, GROUP_S, r.plain_s),
                near: within(self.rest.near, NEAR, r.near),
            },
            hand: Hand { turn: within(self.hand.turn, TURN, 1.0) },
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_a_calm_clean_screen() {
        let d = Display::default();
        assert_eq!((d.look, d.motion, d.contrast), (Look::Colour, Motion::System, Contrast::Normal));
        assert_eq!((d.rest.idle_s, d.rest.group_s, d.rest.plain_s, d.rest.near), (20.0, 12.0, 10.0, 1.0));
        assert_eq!(d.scale, Scale { all: 1.0, file: 1.0, tools: 1.0, values: 1.0, foot: 1.0 });
        assert_eq!(d.valid(), d);
    }

    #[test]
    fn values_out_of_range_go_back_to_their_defaults() {
        let mut d = Display::default();
        d.scale.tools = 3.0;
        d.scale.all = f64::NAN;
        d.scale.foot = 1.25;
        d.hand.turn = 0.0;
        d.rest = Rest { idle_s: 0.0, group_s: 1.0, plain_s: 200.0, near: 9.0 };
        let v = d.valid();
        assert_eq!((v.scale.tools, v.scale.all, v.scale.foot), (1.0, 1.0, 1.25));
        assert_eq!(v.hand.turn, 1.0, "a view that cannot be turned is none");
        assert_eq!(
            (v.rest.idle_s, v.rest.group_s, v.rest.plain_s, v.rest.near),
            (0.0, 12.0, 10.0, 1.0),
            "0 never rests"
        );
    }

    /// Before V129 the settings set two of the three times, so the plain keys always went after 5 s.
    #[test]
    fn a_choice_kept_from_before_reads_as_the_same_choice_twice_as_long() {
        let kept = |idle_s, group_s, plain_s| {
            let r = Rest { idle_s, group_s, plain_s, near: 1.5 }.renewed();
            assert_eq!(r.near, 1.5);
            (r.idle_s, r.group_s, r.plain_s)
        };
        assert_eq!(kept(5.0, 3.0, 5.0), (10.0, 6.0, 6.0), "soon");
        assert_eq!(kept(10.0, 6.0, 5.0), (20.0, 12.0, 10.0), "calm");
        assert_eq!(kept(30.0, 15.0, 5.0), (60.0, 30.0, 30.0), "late");
        assert_eq!(kept(0.0, 0.0, 5.0), (0.0, 0.0, 0.0), "never is never for every key");
        for now in [(10.0, 6.0, 6.0), (20.0, 12.0, 10.0), (60.0, 30.0, 30.0), (0.0, 0.0, 0.0), (8.0, 4.0, 5.0)] {
            assert_eq!(kept(now.0, now.1, now.2), now, "a time of today stays");
        }
    }

    #[test]
    fn choices_are_listed_by_id() {
        assert!(Motion::ALL.iter().zip(Motion::IDS).all(|(m, id)| m.id() == *id));
        assert_eq!((Look::IDS.len(), Contrast::IDS.len()), (Look::ALL.len(), Contrast::ALL.len()));
    }
}
