use std::sync::Arc;

use perihelion_game::Card;

use crate::Settings;

/// Keeps what lasts longer than the program runs.
pub trait Keeper {
    /// Keeps the contents of the game card, unless they are kept already.
    ///
    /// Fails with a reason. The same contents can be given again then.
    fn keep_card(&mut self, card: &Arc<Card>) -> Result<(), String>;

    /// Keeps what the player prefers, in the same way.
    fn keep_settings(&mut self, settings: &Settings) -> Result<(), String>;
}
