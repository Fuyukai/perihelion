use std::{error::Error, fs};

use perihelion_game::{DrawerStage, Game, GameData, Hold, ModuleEditor, Trait};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Builds modules into a ship as in a save state, replays the inputs of a trace, and prints our own.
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
    game.enter(data, Scene::ShipEdit);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.module_editor().map(|editor| describe(game, editor))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, editor: &ModuleEditor) -> String {
    /// The entries of the menus that stand for everything.
    const EVERY_SHAPE: usize = 11;
    const EVERY_CATEGORY: usize = 14;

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
    let menu = match editor.menu {
        None => 0,
        Some(Trait::Shape) => 1,
        Some(Trait::Category) => 2,
    };
    let (by, every) = match editor.selection.by {
        Trait::Category => (0, EVERY_CATEGORY),
        Trait::Shape => (1, EVERY_SHAPE),
    };
    let fittings: Vec<_> = editor
        .fittings
        .iter()
        .map(|fitting| {
            let hold = match fitting.hold {
                Hold::Loose => 0,
                Hold::Fixed => 1,
                Hold::Held => 2,
            };
            let [x, y] = fitting.position;
            format!("{}@{x},{y}:{hold}", fitting.module.number)
        })
        .collect();
    let bill = &game.world.dock.bill;

    format!(
        "stage={stage} inquiry={inquiry} fade={} shift={} speed={:.4} fittings={} selected={} \
         menu={menu} selection={by},{} chosen={} position={} target={:.4} subject={} spent={} \
         returned={} leaving={} clock={}",
        editor.drawer.fade,
        editor.shift,
        editor.speed,
        fittings.join(" "),
        editor.selected,
        editor.selection.value.unwrap_or(every),
        editor.drawer.chosen,
        editor.drawer.scroller.position,
        editor.drawer.scroller.target,
        editor.subject().map_or(0, |module| module.number),
        bill.spent[0],
        bill.returned[0],
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
