use std::{error::Error, fs};

use perihelion_game::{DrawerStage, FighterEditor, FighterFilter, Game, GameData};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Changes the fighters of a ship as in a save state, replays the inputs of a trace, and prints our own.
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
    game.enter(data, Scene::FighterEdit);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.fighter_editor().map(|editor| describe(game, editor))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, editor: &FighterEditor) -> String {
    let stage = match (editor.inquiry, editor.drawer.stage) {
        (Some(inquiry), _) if inquiry.answer.is_some() => 4,
        (Some(_), _) => 5,
        (None, DrawerStage::Closed) => 0,
        (None, DrawerStage::Opening) => 1,
        (None, DrawerStage::Open) => 2,
        (None, DrawerStage::Closing) => 3,
    };
    let inquiry = editor.inquiry.map_or_else(
        || "None".to_owned(),
        |inquiry| {
            let answer = i32::from(inquiry.answer == Some(true));
            format!("{} {answer} {:.4}", inquiry.question as i32, inquiry.slide)
        },
    );
    let filter = match editor.filter {
        FighterFilter::Everything => "all".to_owned(),
        FighterFilter::Size(size) => format!("size{size}"),
        FighterFilter::Class(class) => format!("class{class}"),
    };
    let menu = (editor.menu as i32 - 1).max(0);
    let bill = &game.world.dock.bill;

    format!(
        "stage={stage} inquiry={inquiry} fade={} fighters={}x{} room={} menu={menu} \
         filter={filter} chosen={} position={} target={:.4} offered={} spent={} returned={} \
         leaving={} clock={}",
        editor.drawer.fade,
        editor.fighters.map_or(-1, |fighter| fighter.number),
        editor.count,
        editor.room,
        editor.drawer.chosen,
        editor.drawer.scroller.position,
        editor.drawer.scroller.target,
        i32::from(editor.has_offer),
        bill.spent[2],
        bill.returned[2],
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
