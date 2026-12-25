use std::{error::Error, fs};

use perihelion_game::{Game, GameData, Headline, Outcome, Results};
use perihelion_script::Scene;

use crate::{
    encounter::shot,
    port::start,
    travel::{Replay, numbers},
};

/// Enters the screen after a battle as in a save state, replays the inputs of a trace, and prints
/// our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let first = lines.next().ok_or("the trace is empty")?;
    let [clock, dice, variables @ ..] = &numbers(first)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.clock = u32::try_from(*clock)?;
    game.world.dice.state = dice.cast_unsigned();
    for (number, value) in [1537, 1538, 1539].into_iter().zip(variables) {
        game.script.variables[number].value = i16::try_from(*value)?;
    }
    game.enter(data, Scene::Result);
    start(data, &mut game)?;
    println!("{first}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.results().map(|results| describe(game, results))
    })
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, results: &Results) -> String {
    let flight = &results.flight;
    // The original goes on to the next state in the same pass in which it opens.
    let state = match results.headline {
        Headline::Outcome => 1,
        Headline::Rewards => 2,
        Headline::GameOver => 4,
    };
    let outcome = match results.outcome {
        Outcome::Victory => 0,
        Outcome::Defeat => 1,
        Outcome::Draw => 2,
    };
    let tallies = results.tallies.map(|tally| (tally.shown, tally.total));

    format!(
        "outcome={outcome} state={state} page={} count={} tallies={tallies:?} shot={} position={} turn={} target={:?} angles={:?} distance={} leaving={} clock={} dice={}",
        results.page,
        results.promotions.len(),
        shot(flight),
        flight.position,
        flight.turn,
        flight.view.target,
        flight.view.angles,
        flight.view.distance,
        i32::from(game.is_leaving()),
        game.world.clock,
        game.world.dice.state.cast_signed(),
    )
}
