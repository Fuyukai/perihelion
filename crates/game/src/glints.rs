use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Dice;

/// Glints on white spots of a screen, which are looked for in a different place every time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glints {
    /// Where the search starts in each of the rows that have one.
    pub starts: Vec<[i32; 2]>,
    /// Searches so far, of which every other one is on the same screen.
    searches: u32,
}

impl Glints {
    /// Tells whether the search takes place on what the screen has shown.
    pub const fn is_on_screen(&self) -> bool {
        self.searches > 4
    }

    /// Tells whether the search takes place on a white screen, as at the start.
    pub const fn is_dazzled(&self) -> bool {
        matches!(self.searches, 3 | 4)
    }

    /// Lets a pass go by without a search.
    pub(crate) fn skip(&mut self) {
        self.searches += 1;
        self.starts.clear();
    }

    /// Chooses where to look next, in rows that are not far apart.
    ///
    /// It ends early if everything is white.
    pub(crate) fn search(&mut self, dice: &mut Dice) {
        const ROWS: Range<i32> = 16..160;
        const STEP: usize = 8;
        const SPREAD: u32 = 16;
        /// Rows after which there are as many glints as the screen can have.
        const BRIGHT_ROWS: usize = 5;

        self.searches += 1;
        let limit = if self.is_dazzled() {
            BRIGHT_ROWS
        } else {
            usize::MAX
        };

        let first = ROWS.start + dice.below(SPREAD).cast_signed();
        self.starts = (first..ROWS.end)
            .step_by(STEP)
            .take(limit)
            .map(|y| [dice.below(SPREAD).cast_signed(), y])
            .collect();
    }
}
