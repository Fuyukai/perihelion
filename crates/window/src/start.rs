use std::{error::Error, sync::Arc};

use perihelion_debugger::{Names, Session};
use perihelion_game::{Card, Dice, Game, GameData};
use perihelion_script::Phrasing;
use serde::{Deserialize, Serialize};

use crate::Settings;

/// How the player wants the game to start.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Start {
    /// What the player prefers.
    pub settings: Settings,
    /// Better names than those in the ROM.
    pub names: Option<Names>,
    /// Whether it starts at the title screen in any case, without the logos before it.
    pub at_title: bool,
}

impl Start {
    /// Starts the game with a card.
    pub fn session(
        &self,
        data: &Arc<GameData>,
        card: Arc<Card>,
        dice: Dice,
    ) -> Result<Session, Box<dyn Error>> {
        let mut phrasing =
            Phrasing::new(&data.script, data.variables.clone(), data.speakers.clone());
        if let Some(names) = &self.names {
            names.apply(&mut phrasing)?;
        }

        let start = if self.at_title || self.settings.skips_logos {
            Game::at_title
        } else {
            Game::new
        };
        let game = start(data, card, dice);

        Ok(Session::new(Arc::clone(data), phrasing, game))
    }
}
