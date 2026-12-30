use serde::{Deserialize, Serialize};

/// A model that turns on the upper screen, and changes with what the player looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turntable {
    /// What the model shows, as a row of its table.
    pub number: i32,
    /// How far it has turned.
    pub angle: u16,
    /// What comes next.
    next: Option<i32>,
    /// The last thing that the player looked at.
    pub last: Option<i32>,
}

impl Turntable {
    /// Creates one with the model that is there at first.
    pub(crate) const fn new(number: i32) -> Self {
        Self {
            number,
            angle: 0,
            next: None,
            last: None,
        }
    }

    /// Turns the model if the player looks at something, and gets another one for something else.
    ///
    /// The original loads a model after it has drawn the old one once more.
    pub(crate) fn turn(&mut self, subject: Option<i32>, lower: bool) {
        const TURN: u16 = 50;

        if !lower {
            if let Some(number) = self.next.take() {
                self.number = number;
                self.angle = 0;
            }
            if subject.is_some() {
                self.angle = self.angle.wrapping_sub(TURN);
            }
        }

        self.last = subject.or(self.last);
        if !lower {
            self.next = self.last.filter(|number| *number != self.number);
        }
    }
}
