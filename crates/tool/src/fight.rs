use std::{cell::RefCell, error::Error, fs};

use perihelion_game::{Battle, Battlefield, DataTable, Game, GameData, Outcome};
use perihelion_script::{Scene, Table, Variable};

use crate::{
    recording::recorded_battle,
    travel::{Replay, numbers},
};

/// Variables for the player's orders, which the original writes earlier than we do.
const ORDERS: [usize; 5] = [1145, 1230, 1233, 1234, 1236];

/// What the last line of the output has described.
struct Before {
    variables: Vec<Variable>,
    party: DataTable,
}

/// Enters a battle as in a save state, replays the inputs of a trace, and prints our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let first = lines.next().ok_or("the trace is empty")?;
    let [clock, dice] = numbers(first)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.clock = u32::try_from(clock)?;
    game.world.dice.state = dice.cast_unsigned();
    game.enter(data, Scene::Game);
    println!("{first}");

    let before = RefCell::new(remember(&game));
    let recorded = replay.recording.map(recorded_battle).transpose()?;
    let recorded = recorded.unwrap_or_default();
    eprintln!("{} recorded passes", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        let state = describe(game, game.battle()?);
        let changes = changes(&before.borrow(), game);
        before.replace(remember(game));
        let view = describe_view(game, &game.battle()?.battlefield);
        Some(format!("{state} {changes} | {view}"))
    })
}

fn remember(game: &Game) -> Before {
    Before {
        variables: game.script.variables.clone(),
        party: game.world.table(Table::Party).clone(),
    }
}

/// Describes the state of the scene in the words of the trace.
fn describe(game: &Game, battle: &Battle) -> String {
    let outcome = match battle.outcome {
        None => 0,
        Some(outcome @ (Outcome::Victory | Outcome::Defeat | Outcome::Draw)) => outcome as i32,
    };

    format!(
        "outcome={outcome} event={} glow={} film={} wait={} seed={:08x}",
        i32::from(battle.event.is_some()),
        battle.glow,
        i32::from(!game.world.shows_outside),
        battle.countdown.max(-1),
        game.script.random.seed,
    )
}

/// Describes what the player sees in the words of the trace.
fn describe_view(game: &Game, field: &Battlefield) -> String {
    format!(
        "dice={} focus={} shock={} eye={:?} angles={:?} seat={:?} places={:?}",
        game.world.dice.state.cast_signed(),
        field.focus,
        field.shock,
        field.position,
        field.view.angles,
        field.seat.target,
        field.places(),
    )
}

/// Lists the variables and cells that have changed, with their new values.
fn changes(before: &Before, game: &Game) -> String {
    let variables = before
        .variables
        .iter()
        .zip(&game.script.variables)
        .enumerate()
        .filter(|(id, (old, new))| old.value != new.value && !ORDERS.contains(id))
        .map(|(id, (_, new))| format!("{id}:{}", new.value));

    let party = game.world.table(Table::Party);
    let cells = (0..party.rows())
        .flat_map(|row| (0..party.columns()).map(move |column| (row, column)))
        .filter_map(|(row, column)| {
            let [old, new] =
                [&before.party, party].map(|table| table.get(row as i32, column as i32));
            (old != new).then(|| format!("{row}/{column}:{new}"))
        });
    variables.chain(cells).collect::<Vec<_>>().join(" ")
}
