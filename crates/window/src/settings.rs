use perihelion_game::TextSpeed;
use serde::{Deserialize, Serialize};

/// Where the two screens are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// The upper screen is above the lower one.
    Stacked,
    /// The upper screen is to the left of the lower one.
    SideBySide,
}

/// What the player prefers, whichever game is played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether everything moves as smoothly as the display can show it, and not in the original's
    /// steps.
    pub is_smooth: bool,
    /// Whether scenes in three dimensions are drawn in the size of the window, and not in that of
    /// the original.
    pub is_sharp: bool,
    /// Where the two screens are.
    pub layout: Layout,
    /// Whether stacked screens are as far apart as those of a DS.
    pub has_gap: bool,
    /// How fast text appears.
    pub text_speed: TextSpeed,
    /// Whether buttons light up in any case when they are pressed.
    pub lights_buttons: bool,
    /// Whether things can be touched wherever they are seen.
    pub widens_touch: bool,
    /// Whether dialogue that does not fit on the screen goes on after a page break.
    pub splits_pages: bool,
    /// Whether the list of saves has more slots than fit on the card.
    pub has_more_slots: bool,
    /// Whether the program starts at the title screen.
    pub skips_logos: bool,
    /// How loud the sound is, where one is as loud as the original.
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            is_smooth: true,
            is_sharp: true,
            layout: Layout::Stacked,
            has_gap: false,
            text_speed: TextSpeed::Fast,
            lights_buttons: true,
            widens_touch: true,
            splits_pages: true,
            has_more_slots: true,
            skips_logos: false,
            volume: 1.0,
        }
    }
}
