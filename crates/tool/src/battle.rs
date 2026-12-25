//! Compares the rules of a battle with the original, one step at a time.

use std::{error::Error, fs::File, io::BufRead, io::BufReader, path::Path, sync::Arc};

use perihelion_game::{Card, Dice, GameData, World, WorldHost};
use perihelion_savestate::Memory;
use perihelion_script::{Effect, Engine, Next, ScriptState, Table};

use crate::emulated::EmulatedHost;

/// The script group that each step runs.
const STEP_SCRIPT: u16 = 0x137;
/// Segments after which a step counts as endless.
const LIMIT: usize = 100_000;
/// Where the original calls the script, and where that returns.
const BEFORE: &str = "020f0a08";
const AFTER: &str = "020f0a0c";
/// The orders that the script gives to the scene, with their number in front.
const ORDER_COUNT: u32 = 0x020f_5e0c;
const ORDERS: u32 = 0x020f_5f80;
/// The most of them that fit.
const MOST_ORDERS: usize = 10;
/// Differences to describe for each step.
const SHOWN: usize = 6;

/// Everything that a step can change.
struct Moment {
    script: ScriptState,
    world: World,
    orders: Vec<[u16; 4]>,
}

/// Runs every step of a trace from the memory that the original had, and prints what differs
/// afterwards.
pub fn run(data: &Arc<GameData>, state: &Path, trace: &Path) -> Result<(), Box<dyn Error>> {
    let mut memory = Memory::open(state)?;
    let mut ours = None;
    let [mut steps, mut wrong, mut longest] = [0; 3];
    let mut orders = 0;
    let mut visited = vec![false; data.script.segments().len()];

    for line in BufReader::new(File::open(trace)?).lines() {
        let line = line?;
        let mut words = line.split(' ');
        let (Some("exec"), Some(frame), Some(address)) = (words.next(), words.next(), words.next())
        else {
            continue;
        };
        if ![BEFORE, AFTER].contains(&address) {
            continue;
        }
        restore(&mut memory, words)?;

        if address == BEFORE {
            let mut moment = read(data, &memory);
            let count = step(data, &mut moment, &mut visited)
                .map_err(|problem| format!("frame {frame}: {problem}"))?;
            longest = longest.max(count);
            ours = Some(moment);
            continue;
        }

        let Some(ours) = ours.take() else { continue };
        let original = read(data, &memory);
        orders += original.orders.len();
        steps += 1;

        let differences = compare(data, &original, &ours);
        if !differences.is_empty() {
            wrong += 1;
            println!(
                "frame {frame}: {}",
                differences[..differences.len().min(SHOWN)].join(", ")
            );
        }
    }

    let visited = visited.iter().filter(|is_visited| **is_visited).count();
    println!(
        "{steps} steps, {wrong} differ; {orders} orders, {visited} segments, at most {longest} in a step"
    );
    Ok(())
}

/// Overwrites memory with what a line of the trace shows.
fn restore<'line>(
    memory: &mut Memory,
    words: impl Iterator<Item = &'line str>,
) -> Result<(), Box<dyn Error>> {
    for (address, bytes) in words.filter_map(|word| word.split_once('=')) {
        if address.len() != 8 {
            continue;
        }

        let bytes = (0..bytes.len() / 2)
            .map(|at| u8::from_str_radix(&bytes[at * 2..at * 2 + 2], 16))
            .collect::<Result<Vec<_>, _>>()?;
        memory.write_main(u32::from_str_radix(address, 16)?, &bytes);
    }
    Ok(())
}

fn read(data: &GameData, memory: &Memory) -> Moment {
    let host = EmulatedHost::new(memory.clone());
    let mut world = World::new(data, Arc::new(Card::default()), Dice { state: 0 });
    host.restore(data, &mut world);

    let count = memory.u32(ORDER_COUNT).min(MOST_ORDERS as u32);
    let orders = (0..count)
        .map(|at| [0, 2, 4, 6].map(|offset| memory.u16(ORDERS + at * 8 + offset)))
        .collect();
    Moment {
        script: host.script_state(),
        world,
        orders,
    }
}

/// Runs the script for one step, and returns how many segments that took.
fn step(
    data: &GameData,
    moment: &mut Moment,
    visited: &mut [bool],
) -> Result<usize, Box<dyn Error>> {
    let start = data.script.group_start(STEP_SCRIPT);
    moment.script.segment = start.ok_or("there is no script")?;
    let mut host = WorldHost::new(data, &mut moment.world);
    let mut count = 0;

    loop {
        if count == LIMIT {
            return Err("the script does not end".into());
        }
        visited[moment.script.segment] = true;
        count += 1;

        let mut engine = Engine {
            script: &data.script,
            state: &mut moment.script,
            host: &mut host,
        };
        if !matches!(engine.step()?.next, Next::Segment(_)) {
            break;
        }
    }

    for effect in host.unhandled {
        let Effect::QueueBattleEffect(order) = effect else {
            continue;
        };
        moment.orders.truncate(MOST_ORDERS - 1);
        moment.orders.push(order.map(|value| value as u16));
    }
    Ok(count)
}

fn compare(data: &GameData, original: &Moment, ours: &Moment) -> Vec<String> {
    let mut differences = Vec::new();

    let pairs = original.script.variables.iter().zip(&ours.script.variables);
    for (id, (original, ours)) in (0_u16..).zip(pairs) {
        if original.value != ours.value {
            let name = data.variables.get(id).unwrap_or_default();
            differences.push(format!("{name} {} not {}", ours.value, original.value));
        }
    }

    for table in Table::ALL {
        let [theirs, mine] = [original, ours].map(|moment| moment.world.table(table));
        for row in 0..theirs.rows() {
            for column in 0..theirs.columns() {
                let [theirs, mine] =
                    [theirs, mine].map(|table| table.get(row as i32, column as i32));
                if theirs != mine {
                    differences.push(format!("{table:?}[{row}][{column}] {mine} not {theirs}"));
                }
            }
        }
    }

    if original.script.random != ours.script.random {
        differences.push("random numbers".to_owned());
    }
    if original.orders != ours.orders {
        differences.push(format!(
            "orders {:?} not {:?}",
            ours.orders, original.orders
        ));
    }
    differences
}
