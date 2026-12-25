use std::{error::Error, fs};

use perihelion_game::{Game, GameData, Input, Mode, Motion, Panel, Port, World};
use perihelion_savestate::Memory;
use perihelion_script::{Scene, ScriptHost, Table};

use crate::{
    emulated::EmulatedHost,
    recording::recorded_scene,
    travel::{Replay, numbers},
};

/// Enters a space port as in a save state, replays the inputs of a trace, and prints our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay
        .recording
        .map(recorded_scene)
        .transpose()?
        .unwrap_or_default();
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [view_number, clock, has_departed, _] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.port_view = u8::try_from(view_number)?;
    game.world.clock = u32::try_from(clock)?;
    game.world.has_departed = has_departed != 0;
    game.enter(data, Scene::Spaceport);
    self::start(data, &mut game)?;
    println!("{start}");

    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.port().map(|port| describe(&game.world, port))
    })?;

    if let Some(state) = replay.after {
        leave(data, &mut game);
        report(data, &game, &EmulatedHost::new(Memory::open(state)?));
    }

    Ok(())
}

/// Runs the opening script of a scene.
pub fn start(data: &GameData, game: &mut Game) -> Result<(), Box<dyn Error>> {
    while !game.is_live() {
        if game.advance(data, None).step.is_none() {
            return Err("the scene does not start".into());
        }
    }

    Ok(())
}

/// Goes on until the next scene has started.
pub fn leave(data: &GameData, game: &mut Game) {
    /// More passes than it takes to leave.
    const LIMIT: usize = 100;
    let scene = game.scene();

    for pass in 0..LIMIT {
        if game.scene() != scene || !game.is_live() {
            break;
        }
        game.pass(data, Input::default(), pass % 2 == 1);
    }

    while !game.is_live() && game.advance(data, None).step.is_some() {}
}

/// Prints the variables and the cells of tables that differ from the original's.
pub fn report(data: &GameData, game: &Game, original: &EmulatedHost) {
    let state = original.script_state();
    let variables = game.script.variables.iter().zip(&state.variables);
    eprintln!("the next scene is {}", game.scene());

    for (id, (ours, original)) in variables.enumerate() {
        if ours.value == original.value {
            continue;
        }

        let name = u16::try_from(id).ok().and_then(|id| data.variables.get(id));
        let name = name.unwrap_or("without a name");
        eprintln!(
            "variable {id} ({name}) is {}, not {}",
            ours.value, original.value
        );
    }

    for table in Table::ALL {
        let ours = game.world.table(table);
        let [rows, columns] =
            [ours.rows(), ours.columns()].map(|size| i32::try_from(size).unwrap_or(i32::MAX));

        for (row, column) in (0..rows).flat_map(|row| (0..columns).map(move |at| (row, at))) {
            let [ours, original] = [
                ours.get(row, column),
                original.table_cell(table, row, column),
            ];
            if ours != original {
                eprintln!("{table:?}[{row}][{column}] is {ours}, not {original}");
            }
        }
    }
}

/// Describes the state of the space port in the words of the trace.
fn describe(world: &World, port: &Port) -> String {
    let card = port.card.map_or_else(
        || "None".to_owned(),
        |card| format!("{} {:?}", card.row, card.position),
    );

    format!(
        "mode={} departing={} rest={} port={:?} planet={:?} slide={} card={card} panel={} gate={} light={} ground={} clock={}",
        mode(port.mode),
        i32::from(port.is_departing()),
        port.rest,
        port.outlook.station,
        port.outlook.planet,
        port.slide,
        port.panel,
        port.gate,
        port.whiteness,
        i32::from(port.is_ground),
        world.clock,
    )
}

/// Returns the number that the original has for a mode.
const fn mode(mode: Mode) -> i32 {
    match mode {
        Mode::Menu => 0,
        Mode::Panel(panel, motion) => {
            let first = match panel {
                Panel::Cta => 1,
                Panel::System => 11,
            };
            first
                + match motion {
                    Motion::Start => 0,
                    Motion::Opening => 1,
                    Motion::Open => 2,
                    Motion::Closing => 3,
                    Motion::End => 4,
                }
        }
        Mode::Descent => 6,
        Mode::Landing => 7,
        Mode::Ground => 8,
        Mode::Ascent => 9,
        Mode::Return => 10,
    }
}
