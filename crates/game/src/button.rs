use crate::GameData;

/// A button that is drawn on the lower screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    /// How it looks.
    pub face: Face,
    /// Steps since it started to look like that.
    pub age: u32,
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// It can be pressed.
    Ready,
    /// It has been pressed.
    Pressed,
    /// It does nothing.
    Off,
}

impl Face {
    /// Returns for how many steps a button keeps this look at least.
    pub(crate) const fn duration(self) -> u32 {
        match self {
            Self::Pressed => 12,
            Self::Ready | Self::Off => 2,
        }
    }
}

impl Button {
    /// Moves on by one step, and changes the look if the current one is over.
    ///
    /// Unless it is that of a pressed button, a look stays for `steady` steps.
    pub(crate) fn show(&mut self, face: Face, steady: u32) {
        self.wait();

        let duration = match self.face {
            Face::Pressed => self.face.duration(),
            Face::Ready | Face::Off => steady,
        };
        if face == Face::Pressed || self.age >= duration {
            *self = Self { face, age: 0 };
        }
    }

    /// Moves on by one step.
    pub(crate) const fn wait(&mut self) {
        self.age = self.age.saturating_add(1);
    }
}

/// Returns the number of the part of the lower screen that a point is in, by a file of these.
///
/// Some of the files have several layers, for different things on the same screen.
pub(crate) fn hit(data: &GameData, name: &str, layer: usize, [x, y]: [i32; 2]) -> u8 {
    const CELL: i32 = 4;
    const ROW: i32 = 64;
    const LAYER_SIZE: usize = 0xc00;

    let cell = usize::try_from(y / CELL * ROW + x / CELL).ok();
    let cells = data.file(&format!("/data/Cg/hit/{name}.hit"));

    cell.zip(cells.ok())
        .and_then(|(cell, cells)| cells.get(layer * LAYER_SIZE + cell))
        .copied()
        .unwrap_or_default()
}
