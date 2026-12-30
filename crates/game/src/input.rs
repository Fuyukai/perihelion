use crate::TextSpeed;

/// A set of the console's buttons.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons(
    /// One bit for each button, as the hardware numbers them.
    pub u16,
);

#[allow(missing_docs, reason = "the names are those on the console")]
impl Buttons {
    pub const A: Self = Self(1);
    pub const B: Self = Self(1 << 1);
    pub const START: Self = Self(1 << 3);
    pub const RIGHT: Self = Self(1 << 4);
    pub const LEFT: Self = Self(1 << 5);
    pub const UP: Self = Self(1 << 6);
    pub const DOWN: Self = Self(1 << 7);
    pub const R: Self = Self(1 << 8);
    pub const L: Self = Self(1 << 9);
    pub const Y: Self = Self(1 << 11);

    /// Returns the buttons of two sets.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Tells whether two sets have a button in common.
    pub const fn any(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// A key of a real keyboard, while the player enters a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    /// A character.
    Character(char),
    /// The key that removes the last character.
    Erase,
    /// The key that accepts the name.
    Accept,
}

/// How the player turns the wheel of a mouse, which the original does not have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wheel {
    /// Rows by which it moves a list. Below zero they are towards the start.
    pub rows: i32,
    /// Where the pointer is, from the corner of the lower screen.
    pub at: [i32; 2],
}

/// What the player does during one pass of a scene.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Input {
    /// Buttons that went down just now.
    pub pressed: Buttons,
    /// Buttons that are down.
    pub held: Buttons,
    /// Where a touch of the lower screen started just now.
    pub tap: Option<[i32; 2]>,
    /// Where the lower screen is touched.
    pub touch: Option<[i32; 2]>,
    /// How the player turns the wheel just now.
    pub wheel: Wheel,
    /// The key that the player types just now, while [`Game::is_typing`](crate::Game::is_typing).
    pub typed: Option<Typed>,
    /// How fast the player wants text to appear.
    pub text_speed: TextSpeed,
    /// Whether buttons light up in any case when they are pressed. The original has pictures for
    /// that which it does not always show.
    pub lights_buttons: bool,
    /// Whether things can be touched wherever they are seen. The original has areas for some that
    /// are smaller, and lie a little lower.
    pub widens_touch: bool,
    /// Whether dialogue that does not fit on the screen goes on after a page break. In the original,
    /// it is lost below the edge.
    pub splits_pages: bool,
}
