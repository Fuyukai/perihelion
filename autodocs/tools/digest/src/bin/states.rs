//! Writes save states in every scene and in battles, goes on from them, and compares the game with one that was
//! never interrupted.

#[path = "../starts.rs"]
mod starts;

use std::{error::Error, sync::Arc};

use perihelion_debugger::{Request, Session};
use perihelion_game::{Choice, Dice, Game, GameData, Input, Pending};
use perihelion_script::{Phrasing, Scene};

use starts::{input, load, starts};

/// Frames after which states are written.
const MOMENTS: [usize; 8] = [0, 1, 7, 40, 133, 300, 601, 1100];
/// Frames for which the games are compared.
const LENGTH: usize = 1500;
/// Frames between two comparisons, after the first few.
const INTERVAL: usize = 50;

/// Script variable: the enemy that the next battle is against.
const ENEMY: usize = 1174;
/// Enemies of the first battles of the story.
const ENEMIES: [i16; 6] = [3, 9, 13, 14, 15, 17];

type Play = fn(usize) -> Input;

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;
    let data = Arc::new(data);
    let scenes = starts(&data, &card);
    let elsewhere = scenes[0].clone();

    let scenes = scenes.into_iter().map(|game| (game, input as Play));
    let battles = battles(&data, Game::at_title(&data, card, Dice { state: 1 }));
    let games = scenes.chain(battles.into_iter().map(|game| (game, fight as Play)));

    let mut count = 0;
    let mut differences = 0;
    for (start, play) in games {
        for moment in MOMENTS {
            let mut first = session(&data, start.clone())?;
            for frame in 0..moment {
                first.frame(play(frame));
            }
            // Contrived starts can end in a script that never does.
            if matches!(first.shown().pending(&data), Pending::Fault(_)) {
                continue;
            }

            let mut elsewhere = elsewhere.clone();
            elsewhere.world.card = Arc::clone(first.card());
            let mut second = session(&data, elsewhere)?;
            let scene = first.shown().scene();
            second.restore(&first.snapshot()?)?;
            // This only draws what the state shows.
            second.frame(Input::default());

            count += 1;
            if let Some(frame) = difference(&mut first, &mut second, play, moment) {
                println!("{scene} after {moment} frames differs {frame} frames later");
                differences += 1;
            }
        }
    }

    println!("{count} states, {differences} differences");
    Ok(())
}

/// Plays two games in the same way, and returns when they differ.
fn difference(
    first: &mut Session,
    second: &mut Session,
    play: Play,
    moment: usize,
) -> Option<usize> {
    (0..LENGTH).find(|frame| {
        for session in [&mut *first, &mut *second] {
            session.frame(play(moment + frame));
            session.take_sounds();
        }

        let compares = *frame < 20 || frame % INTERVAL == 0;
        compares && format!("{:?}", first.shown()) != format!("{:?}", second.shown())
    })
}

fn session(data: &Arc<GameData>, game: Game) -> Result<Session, Box<dyn Error>> {
    let phrasing = Phrasing::new(&data.script, data.variables.clone(), data.speakers.clone())?;
    let mut session = Session::new(Arc::clone(data), phrasing, game);
    session.handle(Request::Play);
    Ok(session)
}

/// Returns the game at the start of battles.
fn battles(data: &GameData, mut game: Game) -> Vec<Game> {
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
fn fight(frame: usize) -> Input {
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
