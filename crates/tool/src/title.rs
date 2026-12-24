use std::{error::Error, fs};

use perihelion_game::{Game, GameData, Shot, Title};
use perihelion_script::Scene;

use crate::travel::{Replay, numbers};

/// Enters the title screen as in a save state, replays the inputs of a trace, and prints our
/// own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [clock, dice, again] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.clock = u32::try_from(clock)?;
    game.world.dice.state = dice.cast_unsigned();
    if again != 0 {
        game.world.highlights = game.world.area.highlights;
    }
    game.enter(data, Scene::Title);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.title().map(|title| describe(game, title))
    })
}

/// Describes the state of the title screen in the words of the trace.
fn describe(game: &Game, title: &Title) -> String {
    let shot = match title.shot {
        Shot::First => 0,
        Shot::Second => 1,
        Shot::Third => 2,
    };

    format!(
        "ship={} position={} shot={shot} turn={} target={:?} angles={:?} distance={} timer={} leaving={} clock={} dice={}",
        title.ship.unwrap_or(-1),
        title.position,
        title.turn,
        title.view.target,
        title.view.angles,
        title.view.distance,
        title.idle,
        i32::from(game.is_leaving()),
        game.world.clock,
        game.world.dice.state.cast_signed(),
    )
}
