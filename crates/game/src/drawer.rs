use serde::{Deserialize, Serialize};

use crate::{
    Input,
    scroller::{Scroller, Track},
};

/// Where the list is on the screen.
const TOP: i32 = 32;
const BOTTOM: i32 = 0x80;
const ROW_HEIGHT: i32 = 24;
/// Rows that the list has at least, and that fit on the screen.
const FEWEST_ROWS: usize = 4;

/// How bright the list becomes.
const FULL_FADE: i32 = 31;

/// Whether a list is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawerStage {
    /// It is not there.
    Closed,
    /// It appears.
    Opening,
    /// The player can take something from it.
    Open,
    /// It disappears.
    Closing,
}

/// The list at the right of the lower screen with what a ship can get.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Drawer {
    /// Where it starts on the screen.
    pub left: i32,
    /// Whether it is there.
    pub stage: DrawerStage,
    /// How bright it is, up to 31.
    pub fade: i32,
    /// How far it has moved.
    pub scroller: Scroller,
    /// The chosen row.
    pub chosen: usize,
}

impl Drawer {
    /// Creates an empty list, which starts to appear if it `opens`.
    pub(crate) const fn new(left: i32, opens: bool) -> Self {
        const TRACK: Track = Track {
            length: 0,
            span: 72,
            grip: 24,
            top: TOP,
            bottom: BOTTOM,
            step: 2,
            row: ROW_HEIGHT,
        };

        Self {
            left,
            stage: if opens {
                DrawerStage::Opening
            } else {
                DrawerStage::Closed
            },
            fade: 0,
            scroller: Scroller::new(TRACK, 0),
            chosen: 0,
        }
    }

    /// Tells whether it neither appears nor disappears.
    pub(crate) const fn is_still(&self) -> bool {
        matches!(self.stage, DrawerStage::Closed | DrawerStage::Open)
    }

    /// Lets it appear or disappear further, and returns what it did until now.
    pub(crate) fn fade(&mut self) -> DrawerStage {
        const STEP: i32 = 2;

        let stage = self.stage;
        match stage {
            DrawerStage::Opening => {
                self.fade = (self.fade + STEP).min(FULL_FADE);
                if self.fade == FULL_FADE {
                    self.stage = DrawerStage::Open;
                }
            }
            DrawerStage::Closing => {
                self.fade = (self.fade - STEP).max(0);
                if self.fade == 0 {
                    self.stage = DrawerStage::Closed;
                }
            }
            DrawerStage::Closed | DrawerStage::Open => {}
        }

        stage
    }

    /// Makes room for a number of things.
    pub(crate) fn stretch(&mut self, count: usize) {
        let hidden = i32::try_from(count.saturating_sub(FEWEST_ROWS)).unwrap_or_default();
        self.scroller.stretch(hidden * ROW_HEIGHT);
    }

    /// Goes back to the first row, and chooses it.
    pub(crate) const fn rewind(&mut self) {
        self.scroller.reset();
        self.chosen = 0;
    }

    /// Returns which rows of a number of things are in view.
    pub(crate) fn visible(&self, count: usize) -> impl Iterator<Item = usize> + use<> {
        let count = count.max(FEWEST_ROWS);
        let first = (self.scroller.position / ROW_HEIGHT) as usize;
        let visible = if self.scroller.is_fixed() {
            FEWEST_ROWS
        } else {
            FEWEST_ROWS + 1
        };

        (first..first + visible).map(move |row| row % count)
    }

    /// Lets the player choose one of a number of things, and returns whether they choose another.
    pub(crate) fn choose(&mut self, input: Input, count: usize) -> bool {
        const RIGHT: i32 = 0xf0;

        let row = input
            .tap
            .filter(|[x, y]| (self.left + 1..RIGHT).contains(x) && (TOP + 1..BOTTOM).contains(y))
            .and_then(|[_, y]| {
                usize::try_from((self.scroller.position - TOP + y) / ROW_HEIGHT).ok()
            })
            .filter(|row| *row < count && *row != self.chosen);
        if let Some(row) = row {
            self.chosen = row;
        }

        row.is_some()
    }
}
