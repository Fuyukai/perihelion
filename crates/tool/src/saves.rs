use std::{error::Error, fs, sync::Arc};

use perihelion_game::{
    Buttons, Card, Errand, Game, GameData, Input, Message, Phase, SLOT_COUNT, SaveScreen, World,
};
use perihelion_savestate::Memory;
use perihelion_script::Scene;
use perihelion_view::{GameView, Moment};

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    recording::{compare, pixels, recorded_scenes},
    travel::{Replay, numbers},
};

/// Enters the list of saves as in a save state, replays the inputs of a trace, and prints our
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
    let [loads, is_at_port, clock] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.errand = match (loads, is_at_port) {
        (0, _) => Errand::Save,
        (_, 0) => Errand::LoadAtTitle,
        _ => Errand::Load,
    };
    game.world.clock = u32::try_from(clock)?;
    game.world.card_delay = replay.delay;
    game.enter(data, Scene::Save);
    while !game.is_live() {
        if game.advance(data, None).step.is_none() {
            return Err("the scene does not start".into());
        }
    }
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

        let Some(saves) = game.saves() else {
            break;
        };
        println!("{shown} | {}", describe(&game.world, saves));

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
        compare_cards(&game.world.card, &original.card());
    }

    Ok(())
}

/// Prints which bytes on the card differ from the original's.
fn compare_cards(ours: &Card, original: &Card) {
    let wrong: Vec<_> = ours
        .bytes()
        .iter()
        .zip(original.bytes())
        .enumerate()
        .filter(|(_, (ours, original))| ours != original)
        .collect();

    eprintln!(
        "{} bytes of {SLOT_COUNT} files and the progress differ",
        wrong.len()
    );
    for (at, (ours, original)) in wrong.iter().take(40) {
        eprintln!("byte {at:#x} is {ours:#x}, not {original:#x}");
    }
}

/// Describes the state of the list in the words of the trace.
fn describe(world: &World, saves: &SaveScreen) -> String {
    let phase = match (saves.phase, saves.errand) {
        (Phase::Browse, _) => 0,
        (Phase::Start, Errand::Save) => 1,
        (Phase::Start, _) => 2,
        (Phase::Show, _) => 5,
        (Phase::Hide, _) => 6,
        (Phase::Over, _) => 10,
    };
    let notice = saves.notice.filter(|_| matches!(phase, 5 | 6)).map_or_else(
        || "None".to_owned(),
        |notice| {
            let message = match notice.message {
                Message::Overwrite => 0,
                Message::Load => 1,
                Message::Damaged => 3,
                Message::Saving => 4,
                Message::Loading => 5,
                Message::Saved => 6,
                Message::Loaded => 7,
            };
            let answer = i32::from(notice.is_confirmed);
            format!("{message} {answer} {:.4}", notice.slide)
        },
    );

    format!(
        "state={phase} notice={notice} slot={} drag={} position={} target={:.4} clock={}",
        saves.selected.map_or(-1, |slot| slot as i32),
        i32::from(saves.is_dragged()),
        saves.position,
        saves.target,
        world.clock,
    )
}
