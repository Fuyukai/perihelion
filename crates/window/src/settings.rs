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

/// Whether edges in scenes are smooth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Antialiasing {
    /// Until the graphics card turns out to be too slow for it.
    Automatic,
    /// Always.
    On,
    /// Never.
    Off,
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
    /// Whether edges are smooth in the size of the window.
    pub antialiasing: Antialiasing,
    /// Where the two screens are.
    pub layout: Layout,
    /// Whether stacked screens are as far apart as those of a DS.
    pub has_gap: bool,
    /// How fast text appears.
    pub text_speed: TextSpeed,
    /// How many times as fast as the original the game runs with turbo.
    pub turbo_speed: u32,
    /// Whether buttons light up in any case when they are pressed.
    pub lights_buttons: bool,
    /// Whether things can be touched wherever they are seen.
    pub widens_touch: bool,
    /// Whether the list of saves has more slots than fit on the card.
    pub has_more_slots: bool,
    /// Whether bugs in the game's scripts are fixed.
    pub fixes_scripts: bool,
    /// Whether bugs that make the game harder or easier are fixed, too.
    pub fixes_balance: bool,
    /// Whether the program starts at the title screen.
    pub skips_logos: bool,
    /// Whether the window tells how many pictures it shows in a second.
    pub shows_rate: bool,
    /// How loud the sound is, where one is as loud as the original.
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            is_smooth: true,
            is_sharp: true,
            antialiasing: Antialiasing::Automatic,
            layout: Layout::Stacked,
            has_gap: false,
            text_speed: TextSpeed::Fast,
            turbo_speed: 4,
            lights_buttons: true,
            widens_touch: true,
            has_more_slots: true,
            fixes_scripts: true,
            fixes_balance: false,
            skips_logos: false,
            shows_rate: false,
            volume: 1.0,
        }
    }
}
