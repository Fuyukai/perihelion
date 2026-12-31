//! The first battles of the story, and orders for them.

use perihelion_game::{Choice, Game, GameData, Input, Pending};
use perihelion_script::Scene;

/// Script variable: the enemy that the next battle is against.
const ENEMY: usize = 1174;
/// Enemies of the first battles of the story.
const ENEMIES: [i16; 6] = [3, 9, 13, 14, 15, 17];

/// Returns the game at the start of battles.
pub fn battles(data: &GameData, mut game: Game) -> Vec<Game> {
    const NO_TUTORIAL: i16 = 1;

    game.enter(data, Scene::TitleMenu);
    game.advance(data, Some(Choice::NewGame));
    while game.scene() != Scene::Encounter {
        let choice = match game.pending(data) {
            Pending::Choice(choices) => {
                let reply = Choice::Reply(NO_TUTORIAL);
                Some(if choices.contains(&reply) {
                    reply
                } else {
                    choices[0]
                })
            }
            _ => None,
        };
        game.advance(data, choice);
    }

    let battle = |enemy| {
        let mut game = game.clone();
        game.script.variables[ENEMY].value = enemy;
        game.enter(data, Scene::Encounter);
        while game.pending(data) == Pending::Nothing {
            game.advance(data, None);
        }
        game.advance(data, Some(Choice::Battle));
        game
    };
    ENEMIES.into_iter().map(battle).collect()
}

/// Returns the input for a frame of a battle, which gives one order after another.
pub fn fight(frame: usize) -> Input {
    /// Where the buttons are: normal fire, forward, barrage, and two more.
    const BUTTONS: [[i32; 2]; 5] = [[58, 86], [250, 102], [66, 62], [90, 110], [178, 110]];
    const WAIT: usize = 20;
    const HOLD: usize = 3;

    let button = BUTTONS[frame / WAIT % BUTTONS.len()];
    let since = frame % WAIT;
    Input {
        touch: (since < HOLD).then_some(button),
        tap: (since == 0).then_some(button),
        ..Input::default()
    }
}
