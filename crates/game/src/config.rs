use std::fmt::{self, Display, Formatter};

use perihelion_script::ScriptState;
use serde::{Deserialize, Serialize};

use crate::{Button, Choice, Face, GameData, Input, button::hit};

/// Something that the player can set, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Setting {
    /// Whether the game saves by itself.
    Autosave,
    /// Whether voyages show everything, or hurry.
    CruiseScenes,
    /// Which of two kinds of scenes comes before a battle.
    EncounterScenes,
    /// Whether scenes show how the fleet sets off.
    LaunchScenes,
    /// Whether there are more encounters than usual.
    EncounterRate,
}

impl Setting {
    /// All of them.
    const ALL: [Self; 5] = [
        Self::Autosave,
        Self::CruiseScenes,
        Self::EncounterScenes,
        Self::LaunchScenes,
        Self::EncounterRate,
    ];

    /// Returns the variable that holds it.
    const fn variable(self) -> usize {
        match self {
            Self::Autosave => 1743,
            Self::CruiseScenes => 2059,
            Self::EncounterScenes => 2060,
            Self::LaunchScenes => 1680,
            Self::EncounterRate => 2061,
        }
    }

    /// Returns the value of the variable for the option on the left.
    const fn left_value(self) -> i16 {
        match self {
            Self::Autosave | Self::LaunchScenes => 1,
            Self::CruiseScenes | Self::EncounterScenes | Self::EncounterRate => 0,
        }
    }

    /// Returns its name, and those of its options.
    const fn names(self) -> (&'static str, [&'static str; 2]) {
        match self {
            Self::Autosave => ("Autosave", ["ON", "OFF"]),
            Self::CruiseScenes => ("Cruise Scenes", ["Normal", "Quick"]),
            Self::EncounterScenes => ("Encount Scenes", ["Type 1", "Type 2"]),
            Self::LaunchScenes => ("Launch Scenes", ["ON", "OFF"]),
            Self::EncounterRate => ("Encount Rate", ["Normal", "UP"]),
        }
    }
}

/// One of the two options of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SettingOption {
    /// What it belongs to.
    pub setting: Setting,
    /// Whether it is the one on the left.
    pub is_left: bool,
}

impl Display for SettingOption {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let (name, [left, right]) = self.setting.names();
        write!(f, "{name}: {}", if self.is_left { left } else { right })
    }
}

/// The settings of the game (CONFIG).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigScreen {
    /// The options that are chosen, from top to bottom.
    pub options: Vec<SettingOption>,
    /// The button that chooses the usual options.
    pub defaults: Button,
    /// The button that leaves without a change.
    pub cancel: Button,
    /// The button that leaves with the new options.
    pub done: Button,
    /// Passes so far.
    pub passes: u32,
}

impl ConfigScreen {
    /// Opens the settings. The last one is only there once the game was finished.
    pub(crate) fn open(script: &ScriptState) -> Self {
        const HAS_FINISHED: usize = 1744;

        let is_offered = |setting: &Setting| {
            *setting != Setting::EncounterRate || script.variables[HAS_FINISHED].value != 0
        };
        let button = Button {
            face: Face::Ready,
            age: u32::MAX,
        };

        Self {
            options: Setting::ALL
                .into_iter()
                .filter(is_offered)
                .map(|setting| SettingOption {
                    setting,
                    is_left: script.variables[setting.variable()].value == setting.left_value(),
                })
                .collect(),
            defaults: button,
            cancel: button,
            done: button,
            passes: 0,
        }
    }

    /// Lists what the player can do.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let others = self.options.iter().map(|option| SettingOption {
            is_left: !option.is_left,
            ..*option
        });

        others
            .map(Choice::Set)
            .chain([Choice::Defaults, Choice::Done, Choice::Back])
            .collect()
    }

    /// Chooses an option.
    pub(crate) fn set(&mut self, chosen: SettingOption) {
        for option in &mut self.options {
            if option.setting == chosen.setting {
                *option = chosen;
            }
        }
    }

    /// Chooses the usual options.
    pub(crate) fn restore(&mut self) {
        for option in &mut self.options {
            option.is_left = option.setting != Setting::Autosave;
        }
    }

    /// Lets the options take effect.
    pub(crate) fn apply(&self, script: &mut ScriptState) {
        for SettingOption { setting, is_left } in &self.options {
            let value = setting.left_value() ^ i16::from(!is_left);
            script.variables[setting.variable()].value = value;
        }
    }

    /// Goes through one pass of the main loop, and returns what the player does.
    ///
    /// Buttons only work while `is_open`.
    pub(crate) fn pass(&mut self, data: &GameData, input: Input, is_open: bool) -> Option<Choice> {
        const DEFAULTS: u8 = 20;
        const CANCEL: u8 = 30;
        const DONE: u8 = 40;
        const STEADY: u32 = 2;

        self.passes += 1;
        let tap = input.tap.filter(|_| is_open);
        let touched = tap.map_or(0, |tap| hit(data, "I000", 0, tap));

        for (button, number) in [
            (&mut self.defaults, DEFAULTS),
            (&mut self.cancel, CANCEL),
            (&mut self.done, DONE),
        ] {
            let face = if touched == number {
                Face::Pressed
            } else {
                Face::Ready
            };
            button.show(face, STEADY);
        }

        match touched {
            0 => None,
            DEFAULTS => Some(Choice::Defaults),
            CANCEL => Some(Choice::Back),
            DONE => Some(Choice::Done),
            _ => {
                // Each row has two numbers, of which the odd one is on the left.
                let place = usize::from(touched - 1);
                let option = self.options.get(place / 2)?;
                let is_left = place % 2 == 0;
                (option.is_left != is_left)
                    .then_some(Choice::Set(SettingOption { is_left, ..*option }))
            }
        }
    }
}
