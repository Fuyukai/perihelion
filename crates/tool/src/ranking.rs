use std::{error::Error, fs};

use perihelion_game::{Game, GameData, Ranking};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report, start},
    travel::{Replay, numbers},
};

/// Opens the ranking of fleets as in a save state, replays the inputs of a trace, and prints our own.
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
    game.enter(data, Scene::Ranking);
    start(data, &mut game)?;
    println!("{first}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.ranking().map(|ranking| describe(game, ranking))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, ranking: &Ranking) -> String {
    format!(
        "player={} placed={} position={} target={} leaving={} clock={}",
        ranking.player,
        i32::from(ranking.distant_rank.is_none()),
        ranking.position,
        ranking.target,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
