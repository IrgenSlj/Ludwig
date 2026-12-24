//! What is done to a part's own solid once its region has made it: it is hollowed out, and the rim of either end is rounded or
//! cut off. After that it is joined with other parts and split. The figure rounds every other edge, where it draws a corner.

use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};

/// An end of a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// On the figure's plane.
    Back,
    /// Towards whoever looks at the figure: the top of what a plan draws.
    Front,
}

impl End {
    pub const ALL: [End; 2] = [End::Front, End::Back];

    pub fn word(self) -> &'static str {
        match self {
            End::Back => "back",
            End::Front => "front",
        }
    }

    pub fn read(word: &str) -> Option<End> {
        End::ALL.into_iter().find(|e| e.word() == word)
    }

    /// What it is called as the part stands on `frame`: top or bottom where the figure lies flat.
    pub fn seen(self, frame: &Frame) -> &'static str {
        match frame.faces() {
            Some(up) if up == (self == End::Front) => "top",
            Some(_) => "bottom",
            None => self.word(),
        }
    }
}

/// Only a wall of this thickness is left, mm, inside the faces as drawn; at an open end there is none.
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    pub thick: f64,
    pub open: Vec<End>,
}

/// What becomes of all edges round an end, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rim {
    /// Rounded with this radius.
    Round(f64),
    /// Cut off this far from the edge on both sides.
    Cut(f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finish {
    pub shell: Option<Shell>,
    pub front: Option<Rim>,
    pub back: Option<Rim>,
}

impl Finish {
    pub fn rim(&mut self, end: End) -> &mut Option<Rim> {
        match end {
            End::Front => &mut self.front,
            End::Back => &mut self.back,
        }
    }

    /// The ends whose rim is eased, with how.
    pub fn rims(&self) -> impl Iterator<Item = (End, Rim)> {
        [(End::Front, self.front), (End::Back, self.back)].into_iter().filter_map(|(end, rim)| Some((end, rim?)))
    }

    /// Why the book cannot take it.
    pub(crate) fn fault(&self) -> Option<&'static str> {
        let length = |x: f64| x.is_finite() && x > 0.0;
        if self.shell.as_ref().is_some_and(|s| !length(s.thick)) {
            return Some("a shell's thickness must be positive");
        }
        if self.shell.as_ref().is_some_and(|s| s.open.iter().enumerate().any(|(i, end)| s.open[..i].contains(end))) {
            return Some("a shell is open at an end once");
        }
        let odd = self.rims().any(|(_, Rim::Round(size) | Rim::Cut(size))| !length(size));
        odd.then_some("a rim's size must be positive")
    }
}

impl ToJson for Finish {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field_if(self.shell.is_some(), "shell", &self.shell)
            .field_if(self.front.is_some(), "front", &self.front)
            .field_if(self.back.is_some(), "back", &self.back);
    }
}

impl FromJson for Finish {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { shell: f.opt("shell")?, front: f.opt("front")?, back: f.opt("back")? })
    }
}

impl ToJson for Shell {
    fn write(&self, out: &mut Out) {
        let open: Vec<&str> = self.open.iter().map(|e| e.word()).collect();
        out.obj().field("thick", &self.thick).field_if(!open.is_empty(), "open", &open);
    }
}

impl FromJson for Shell {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let open = f.or("open", Vec::<String>::new())?;
        let open =
            open.iter().map(|word| End::read(word).ok_or_else(|| Error::new("a part is open at its front or back")));
        Ok(Self { thick: f.req("thick")?, open: open.collect::<Result<_, _>>()? })
    }
}

impl ToJson for Rim {
    fn write(&self, out: &mut Out) {
        match self {
            Rim::Round(size) => out.obj().field("round", size),
            Rim::Cut(size) => out.obj().field("cut", size),
        };
    }
}

impl FromJson for Rim {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        match f.opt("round")? {
            Some(size) => Ok(Rim::Round(size)),
            None => Ok(Rim::Cut(f.req("cut")?)),
        }
    }
}
