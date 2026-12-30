use serde::{Deserialize, Serialize};

use crate::{Buttons, Choice, Input};

/// A logo that the game shows when it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Emblem {
    /// That of the publisher.
    Sega,
    /// That of the format of films.
    Mobiclip,
    /// That of the format of recordings.
    Criware,
    /// That of Nintendo.
    Nintendo,
}

impl Emblem {
    /// Returns the logo that the same scene shows next.
    pub(crate) const fn next(self) -> Option<Self> {
        match self {
            Self::Mobiclip => Some(Self::Criware),
            Self::Criware => Some(Self::Nintendo),
            Self::Sega | Self::Nintendo => None,
        }
    }
}

/// The scenes that show a logo for a while.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logo {
    /// The logo.
    pub emblem: Emblem,
    /// Passes since it showed without any white.
    age: u32,
}

impl Logo {
    /// Opens the scene.
    pub(crate) const fn open(emblem: Emblem) -> Self {
        Self { emblem, age: 0 }
    }

    /// Lets a picture of the screen pass while the logo shows, and returns what ends it.
    pub(crate) fn pass(&mut self, input: Input) -> Option<Choice> {
        const PATIENCE: u32 = 90;
        const LENGTH: u32 = 180;

        self.age += 1;
        if self.age >= LENGTH {
            return Some(Choice::Wait);
        }

        let wants_on = input.tap.is_some() || input.pressed.any(Buttons::A.with(Buttons::START));
        (self.age > PATIENCE && wants_on).then_some(Choice::Skip)
    }
}
