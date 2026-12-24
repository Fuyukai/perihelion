use std::{error::Error, fs};

use perihelion_game::{Card, Errand, GameData, Message, Phase, SLOT_COUNT, SaveScreen, World};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Enters the list of saves as in a save state, replays the inputs of a trace, and prints our
/// own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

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
    game.enter(data, Scene::Save);
    while !game.is_live() {
        if game.advance(data, None).step.is_none() {
            return Err("the scene does not start".into());
        }
    }
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.saves().map(|saves| describe(&game.world, saves))
    })?;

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
        i32::from(saves.scroller.is_dragged()),
        saves.scroller.position,
        saves.scroller.target,
        world.clock,
    )
}
