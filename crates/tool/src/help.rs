use std::{error::Error, fs};

use perihelion_game::{Game, GameData, HelpScreen};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Opens the help as in a save state, replays the inputs of a trace, and prints our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [clock] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.clock = u32::try_from(clock)?;
    game.enter(data, Scene::Help);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.help().map(|help| describe(game, help))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, help: &HelpScreen) -> String {
    let number = |topic: Option<usize>| topic.and_then(|topic| i32::try_from(topic).ok());

    format!(
        "stage={} topic={} first={:?} positions={:?} fade={} leaving={} clock={}",
        help.stage as i32,
        number(help.topic).unwrap_or(-1),
        [help.topic_list.first, help.article_list.first],
        [help.topic_list.position, help.article_list.position],
        help.fade,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
