use std::sync::{Arc, mpsc::Sender};

use perihelion_game::Card;

use crate::{Photo, Settings};

/// Keeps what lasts longer than the program runs.
pub trait Keeper {
    /// Keeps the contents of the game card, unless they are kept already.
    ///
    /// Fails with a reason. The same contents can be given again then.
    fn keep_card(&mut self, card: &Arc<Card>) -> Result<(), String>;

    /// Keeps what the player prefers, in the same way.
    fn keep_settings(&mut self, settings: &Settings) -> Result<(), String>;

    /// Keeps a picture of the screens.
    ///
    /// The report is sent when that is done, and says where the picture is, or why it could not be kept.
    fn keep_photo(&mut self, photo: Photo, report: Sender<Result<String, String>>);
}
