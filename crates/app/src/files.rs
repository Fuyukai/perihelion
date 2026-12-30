use std::sync::{Arc, mpsc::Sender};

use perihelion_game::Card;
use perihelion_window::{Keeper, Photo, Settings};

use crate::{album::Album, settings::SettingsFile, storage::Storage};

/// The files of the current user.
#[derive(Debug)]
pub struct Files {
    /// The saves.
    pub storage: Storage,
    /// What the player prefers.
    pub settings: SettingsFile,
    /// The pictures that the player takes.
    pub album: Album,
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

    fn keep_photo(&mut self, photo: Photo, report: Sender<Result<String, String>>) {
        let added = self.album.add(&photo.scene, &photo.file);
        let outcome = added
            .map(|path| path.display().to_string())
            .map_err(|problem| problem.to_string());
        // Without a window nobody asks.
        let _ = report.send(outcome);
    }

    fn keep_state(&mut self, place: usize, file: Arc<Vec<u8>>, report: Sender<Result<(), String>>) {
        let stored = self.storage.store_state(place, &file);
        // Without a window nobody asks.
        let _ = report.send(stored.map_err(|problem| problem.to_string()));
    }
}
