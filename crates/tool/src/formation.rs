use std::{error::Error, fs};

use perihelion_game::{Flip, Formation, FormationStage, Game, GameData, Menu, SHIP_COUNT};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Arranges the fleet as in a save state, replays the inputs of a trace, and prints our own.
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
    game.enter(data, Scene::Formation);
    while !game.is_live() {
        if game.advance(data, None).step.is_none() {
            return Err("the scene does not start".into());
        }
    }
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.formation()
            .map(|formation| describe(data, game, formation))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the scene in the words of the trace.
fn describe(data: &GameData, game: &Game, formation: &Formation) -> String {
    let stage = match formation.stage {
        FormationStage::Idle => 0,
        FormationStage::Flip(Flip::Out) => 3,
        FormationStage::Flip(Flip::In) => 4,
        FormationStage::Ask => 5,
        FormationStage::Answer | FormationStage::Over => 6,
    };
    let inquiry = formation.inquiry.filter(|_| stage >= 5).map_or_else(
        || "None".to_owned(),
        |inquiry| {
            let answer = i32::from(inquiry.answer == Some(true));
            format!("{} {answer} {:.4}", inquiry.question as i32, inquiry.slide)
        },
    );

    let cells = formation.cells.map(|cell| {
        let mark = if cell.is_taken { "*" } else { "" };
        format!("{}{mark}", cell.number)
    });
    let fleet: Vec<_> = (0..SHIP_COUNT)
        .filter_map(|record| game.world.ship(data, record))
        .map(|ship| format!("{}@{}", ship.order, ship.place))
        .collect();

    let room = &formation.room;
    let [lower, upper] = room.blends;
    format!(
        "stage={stage} inquiry={inquiry} blends={lower},{upper} cells={} chosen={} carried={} fleet={} \
         selected={} class={} key={} menus={},{} drag={} position={} target={:.4} drawing={} model={} \
         distance={} leaving={} clock={}",
        cells.join(" "),
        formation.chosen,
        formation.carried.unwrap_or(-1),
        fleet.join(" "),
        room.selected,
        room.order.class.unwrap_or(5),
        room.order.key as i32,
        i32::from(room.order.key_menu == Menu::Open),
        i32::from(room.order.class_menu == Menu::Open),
        i32::from(room.scroller.is_dragged()),
        room.scroller.position,
        room.scroller.target,
        i32::from(room.shows_drawing),
        room.next_model.unwrap_or(-1),
        room.distance,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
