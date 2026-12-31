use std::{error::Error, sync::Arc};

use perihelion_debugger::Session;
use perihelion_game::{Card, Dice, Game, GameData};
use perihelion_patches::{Patcher, balance_fixes, fixes};
use perihelion_rom::Rom;
use perihelion_script::{Annotations, Phrasing};
use serde::{Deserialize, Serialize};

use crate::Settings;

/// How the player wants the game to start.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Start {
    /// What the player prefers.
    pub settings: Settings,
    /// Whether it starts at the title screen in any case, without the logos before it.
    pub at_title: bool,
    /// What the reader of the scripts knows about them, for the debugger.
    pub annotations: Annotations,
    /// Whether there is no debugger, so that nothing has to remember what happened.
    pub is_alone: bool,
}

impl Start {
    /// Loads the game's data, with the fixes for its scripts if the player wants them.
    pub fn data(&self, rom: Arc<Rom>) -> Result<GameData, Box<dyn Error>> {
        let mut wanted = Vec::new();
        if self.settings.fixes_scripts {
            wanted.extend(fixes()?);
        }
        if self.settings.fixes_balance {
            wanted.extend(balance_fixes()?);
        }
        if wanted.is_empty() {
            return Ok(GameData::load(rom)?);
        }

        let mut patcher = Patcher::new(rom.file(GameData::SCRIPT)?);
        for fix in wanted {
            // The game can be played without it, such as with a ROM that has been changed already.
            if let Err(problem) = patcher.add(&fix) {
                eprintln!("Without the fix “{}”: {problem}", fix.title);
            }
        }
        let script = patcher.finish();
        Ok(GameData::with_script(rom, script)?)
    }

    /// Starts the game with a card.
    pub fn session(
        &self,
        data: &Arc<GameData>,
        card: Arc<Card>,
        dice: Dice,
    ) -> Result<Session, Box<dyn Error>> {
        let phrasing = Phrasing::new(&data.script, data.variables.clone(), data.speakers.clone())?
            .annotated(self.annotations.clone());

        let start = if self.at_title || self.settings.skips_logos {
            Game::at_title
        } else {
            Game::new
        };
        let game = start(data, card, dice);

        let mut session = Session::new(Arc::clone(data), phrasing, game);
        session.show_more_slots(self.settings.has_more_slots);
        session.forgets = self.is_alone;
        Ok(session)
    }
}
