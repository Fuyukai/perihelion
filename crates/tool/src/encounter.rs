use std::{error::Error, fs};

use perihelion_game::{Display, Encounter, Flight, Game, GameData, Shot};
use perihelion_script::Scene;

use crate::{
    port::start,
    travel::{Replay, numbers},
};

/// Enters the screen before a battle as in a save state, replays the inputs of a trace, and prints
/// our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let first = lines.next().ok_or("the trace is empty")?;
    let [clock, dice] = numbers(first)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.clock = u32::try_from(clock)?;
    game.world.dice.state = dice.cast_unsigned();
    game.enter(data, Scene::Encounter);
    start(data, &mut game)?;
    println!("{first}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.encounter().map(|encounter| describe(game, encounter))
    })
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, encounter: &Encounter) -> String {
    let display = match &encounter.display {
        Display::Path(path) => format!("time={}", path.time),
        Display::Flight {
            flight,
            drift,
            offsets,
        } => format!(
            "shot={} position={} turn={} drift={drift:?} offsets={offsets:?}",
            shot(flight),
            flight.position,
            flight.turn,
        ),
    };

    format!(
        "{display} target={:?} angles={:?} distance={} leaving={} clock={} dice={}",
        encounter.view.target,
        encounter.view.angles,
        encounter.view.distance,
        i32::from(game.is_leaving()),
        game.world.clock,
        game.world.dice.state.cast_signed(),
    )
}

/// Returns the number that the original has for the shot of a flight.
pub const fn shot(flight: &Flight) -> i32 {
    match flight.shot {
        Shot::First => 0,
        Shot::Second => 1,
        Shot::Third => 2,
    }
}
