use std::{error::Error, fs};

use perihelion_game::{CrewEditor, Game, GameData, Subject};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Gives people posts as in a save state, replays the inputs of a trace, and prints our own.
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
    game.enter(data, Scene::CrewEdit);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.crew_editor().map(|editor| describe(game, editor))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, editor: &CrewEditor) -> String {
    let list = |numbers: Vec<i32>| {
        let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
        numbers.join(" ")
    };
    let inquiry = editor.inquiry.map_or_else(
        || "None".to_owned(),
        |inquiry| {
            let answer = i32::from(inquiry.answer == Some(true));
            let stage = if inquiry.answer.is_some() { 4 } else { 5 };
            let question = inquiry.question as i32;
            format!("{stage} {question} {answer} {:.4}", inquiry.slide)
        },
    );
    let people = editor.people.iter().map(|candidate| candidate.person);

    format!(
        "inquiry={inquiry} crew={} people={} key={} menu={} selected={} drag={} position={} target={:.4} \
         post={} holder={} group={} chart={},{},{} countdown={} leaving={} clock={}",
        list(game.world.crew.to_vec()),
        list(people.collect()),
        editor.key.map_or(0, |value| value + 1),
        i32::from(editor.menu.is_open),
        editor.selected,
        i32::from(editor.scroller.is_dragged()),
        editor.scroller.position,
        editor.scroller.target,
        editor.post,
        i32::from(editor.subject == Subject::Holder),
        editor.group,
        i32::from(editor.chart.is_dragged()),
        editor.chart.position,
        editor.chart.target,
        editor.countdown,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
