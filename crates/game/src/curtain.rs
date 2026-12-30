use serde::{Deserialize, Serialize};

/// Steps from open to closed.
const CLOSED: i32 = 17;
/// Level from which the screens are entirely white.
const FULL: i32 = 15;
const FULL_WHITENESS: i32 = 16;

/// The fade through white between scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Curtain {
    level: i32,
}

impl Default for Curtain {
    /// Returns a closed curtain, which is how every scene starts.
    fn default() -> Self {
        Self { level: CLOSED }
    }
}

impl Curtain {
    /// Returns how white the screens are, in sixteenths.
    pub const fn whiteness(self) -> i32 {
        if self.level >= FULL {
            FULL_WHITENESS
        } else {
            self.level
        }
    }

    /// Tells whether the scene behind it shows without any white.
    pub(crate) const fn is_open(self) -> bool {
        self.level == 0
    }

    /// Tells whether the scene behind it can be left.
    pub(crate) const fn is_closed(self) -> bool {
        self.level == CLOSED
    }

    /// Opens by one step. This happens on every frame.
    pub(crate) fn open(&mut self) {
        self.level = (self.level - 1).max(0);
    }

    /// Closes by one step. This happens on every frame once a scene is over.
    pub(crate) fn close(&mut self) {
        self.level = (self.level + 1).min(CLOSED);
    }

    /// Opens at once.
    pub(crate) const fn clear(&mut self) {
        self.level = 0;
    }

    /// Closes at once.
    pub(crate) const fn shut(&mut self) {
        self.level = CLOSED;
    }
}
