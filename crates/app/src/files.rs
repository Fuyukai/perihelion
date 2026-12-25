use std::sync::Arc;

use perihelion_game::Card;
use perihelion_window::{Keeper, Settings};

use crate::{settings::SettingsFile, storage::Storage};

/// The files of the current user.
#[derive(Debug)]
pub struct Files {
    /// The saves.
    pub storage: Storage,
    /// What the player prefers.
    pub settings: SettingsFile,
}

impl Keeper for Files {
    fn keep_card(&mut self, card: &Arc<Card>) -> Result<(), String> {
        let stored = self.storage.store(card);
        stored.map_err(|problem| problem.to_string())
    }

    fn keep_settings(&mut self, settings: &Settings) -> Result<(), String> {
        let stored = self.settings.store(settings);
        stored.map_err(|problem| problem.to_string())
    }
}
