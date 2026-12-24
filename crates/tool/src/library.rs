use std::{error::Error, fs};

use perihelion_game::{Bookmark, Category, Game, GameData, Library};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    recording::recorded_library,
    travel::{Replay, numbers},
};

/// Enters the database as in a save state, replays the inputs of a trace, and prints our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [category, selected, scroll, clock] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    let number = u8::try_from(category)?;
    game.world.category = Category::from_number(number).ok_or("there is no such category")?;
    game.world.bookmarks[usize::from(number)] = Bookmark {
        selected: usize::try_from(selected)?,
        scroll: i32::try_from(scroll)?,
    };
    game.world.clock = u32::try_from(clock)?;
    let starts_above = trace
        .lines()
        .nth(1)
        .is_some_and(|line| line.starts_with("in 0"));
    let recorded = replay
        .recording
        .map(|prefix| recorded_library(prefix, starts_above))
        .transpose()?
        .unwrap_or_default();
    game.enter(data, Scene::Library);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.library().map(|library| describe(game, library))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the database in the words of the trace.
fn describe(game: &Game, library: &Library) -> String {
    let scroller = &library.scroller;

    format!(
        "rows={} selected={} drag={} position={} target={:.4} zoom={} spin={} leaving={} clock={}",
        library.row_count(),
        library.selected,
        i32::from(scroller.is_dragged()),
        scroller.position,
        scroller.target,
        library.next_distance,
        library.spin,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
