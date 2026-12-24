use std::{error::Error, fs};

use perihelion_game::{Game, GameData, Page, TitleMenu};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Enters the title menu as in a save state, replays the inputs of a trace, and prints our
/// own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [opens, clock] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.opens_database = opens != 0;
    game.world.clock = u32::try_from(clock)?;
    game.enter(data, Scene::TitleMenu);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.title_menu().map(|menu| describe(game, menu))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the menu in the words of the trace.
fn describe(game: &Game, menu: &TitleMenu) -> String {
    let page = match menu.page {
        Page::Main => 0,
        Page::Opening => 1,
        Page::Database => 2,
        Page::Closing => 3,
    };
    let labels = menu.entries.iter().chain(&menu.categories);
    let rows: Vec<_> = labels.map(|label| label.row.unwrap_or_default()).collect();

    format!(
        "state={page} blend={} timer={} rows={rows:?} leaving={} clock={}",
        menu.blend,
        menu.idle,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
