use std::{error::Error, fs, sync::Arc};

use perihelion_game::{Buttons, Game, GameData, Input, Page, TitleMenu};
use perihelion_savestate::Memory;
use perihelion_script::Scene;
use perihelion_view::{GameView, Moment};

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    recording::{compare, pixels, recorded_scenes},
    travel::{Replay, numbers},
};

/// Enters the title menu as in a save state, replays the inputs of a trace, and prints our
/// own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay
        .recording
        .map(recorded_scenes)
        .transpose()?
        .and_then(|scenes| scenes.into_iter().max_by_key(Vec::len))
        .unwrap_or_default();
    let mut view = GameView::new(data)?;

    let original = EmulatedHost::new(Memory::open(replay.state)?);
    let mut game = Game::new(data, Arc::default());
    game.script = original.script_state();
    original.restore(data, &mut game.world);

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
    for (index, line) in lines.enumerate() {
        let shown = line.split(" | ").next().unwrap_or_default();
        let [phase, pressed, held, tap_x, tap_y, x, y] = numbers(shown)?[..] else {
            return Err("a line of the trace has no input".into());
        };
        let point = |x: i64, y: i64| (y != -1).then_some([x as i32, y as i32]);

        let input = Input {
            pressed: Buttons(u16::try_from(pressed)?),
            held: Buttons(u16::try_from(held)?),
            tap: point(tap_x, tap_y),
            touch: point(x, y),
            ..Input::default()
        };
        game.pass(data, input, phase == 1);

        let Some(menu) = game.title_menu() else {
            break;
        };
        println!("{shown} | {}", describe(&game, menu));

        let layer = usize::from(phase == 0);
        if let Some(original) = recorded.get(index) {
            compare(index, original, &view.commands(data, &game, layer)?);
        }

        if let Some(directory) = replay.pictures {
            let moments = [0, 1].map(|at| (at == layer).then_some(Moment::Now));
            let frames = view.draw(data, &game, moments)?;
            for frame in frames.iter().flatten() {
                fs::write(directory.join(format!("{index:05}.rgb")), pixels(frame))?;
            }
        }
    }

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
