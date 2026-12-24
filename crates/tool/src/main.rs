//! Command-line access to the game's scripts.

mod dialogue;
mod emulated;
mod geometry;
mod map;
mod recording;

use std::{error::Error, path::PathBuf};

use clap::{Parser, Subcommand};
use perihelion_game::GameData;
use perihelion_rom::Rom;
use perihelion_savestate::Memory;
use perihelion_script::{Engine, Listing, Next, Phrasing, Script, SpeakerNames, VariableNames};

use crate::emulated::EmulatedHost;

#[derive(Debug, Parser)]
#[command(about)]
struct Arguments {
    /// Path to the ROM image.
    #[arg(long, env = "PERIHELION_ROM")]
    rom: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Prints a readable listing of script groups.
    Show {
        /// Group numbers, in decimal or prefixed hexadecimal.
        #[arg(required = true, value_parser = parse_group)]
        groups: Vec<u16>,
    },
    /// Replays a trace of the original's dialogue scene, for comparison.
    Dialogue {
        /// Trace written by `autodocs/tools/text_trace.py`.
        trace: PathBuf,
        /// Segment at which the scene starts, if it is not the usual one.
        #[arg(long)]
        segment: Option<usize>,
        /// Directory that receives the screen that each pass draws.
        #[arg(long)]
        pictures: Option<PathBuf>,
        /// Value of the counter at `0x027e00a0` when the trace starts. Shakes follow it.
        #[arg(long, default_value_t = 0)]
        clock: u32,
        /// State of the generator at `0x02074134` when the trace starts. Effects follow it.
        #[arg(long)]
        dice: Option<u64>,
        /// Recording of the commands that the original sent during the trace, to compare
        /// with ours. This is what `geometry` was given in the script of
        /// `autodocs/tools/melon`.
        #[arg(long)]
        recording: Option<String>,
    },
    /// Replays a trace of the original's star map, for comparison.
    Map {
        /// melonDS save state from just before the map opened.
        state: PathBuf,
        /// Trace written by `autodocs/tools/map_trace.py`.
        trace: PathBuf,
        /// Directory that receives the screen that each pass draws.
        #[arg(long)]
        pictures: Option<PathBuf>,
        /// Recording of the commands that the original sent, from the same start.
        #[arg(long)]
        recording: Option<String>,
    },
    /// Draws recorded geometry commands, and compares the pictures with the original's.
    Geometry {
        /// What `geometry` was given in the script of `autodocs/tools/melon`.
        prefix: String,
        /// Directory that receives our pictures.
        #[arg(long)]
        pictures: Option<PathBuf>,
    },
    /// Runs every group from a save state and prints a digest of each result.
    RunAll {
        /// Path to a melonDS save state.
        state: PathBuf,
        /// Number of segments after which a run is cut short.
        #[arg(long, default_value_t = 2000)]
        limit: usize,
    },
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let rom = Rom::open(&arguments.rom)?;
    let script = Script::parse(rom.file("/data/Event/SpaceShip.scx")?.to_vec())?;
    let names = VariableNames::parse(rom.file("/data/Event/SpaceShip.h")?);

    match arguments.action {
        Action::Show { groups } => {
            let speakers = SpeakerNames::read(|address| rom.program(address))
                .ok_or("the ROM has no table of speaker names")?;

            let phrasing = Phrasing {
                variables: names,
                speakers,
                labels: script.labels().clone(),
            };

            for group in groups {
                println!("{}", Listing::new(&script, &phrasing, group));
            }
        }
        Action::Dialogue {
            trace,
            segment,
            pictures,
            clock,
            dice,
            recording,
        } => {
            let data = GameData::load(rom)?;
            let replay = dialogue::Replay {
                trace: &trace,
                segment,
                clock,
                dice,
                pictures: pictures.as_deref(),
                recording: recording.as_deref(),
            };
            replay.run(&data)?;
        }
        Action::Map {
            state,
            trace,
            pictures,
            recording,
        } => {
            let data = GameData::load(rom)?;
            let replay = map::Replay {
                state: &state,
                trace: &trace,
                pictures: pictures.as_deref(),
                recording: recording.as_deref(),
            };
            replay.run(&data)?;
        }
        Action::Geometry { prefix, pictures } => geometry::compare(&prefix, pictures.as_deref())?,
        Action::RunAll { state, limit } => run_all(&script, &Memory::open(&state)?, limit),
    }

    Ok(())
}

fn parse_group(source: &str) -> Result<u16, std::num::ParseIntError> {
    source
        .strip_prefix("0x")
        .map_or_else(|| source.parse(), |digits| u16::from_str_radix(digits, 16))
}

/// Runs each group on a fresh copy of the emulated memory.
///
/// Each output line holds the group, the outcome, the number of segments, the
/// last segment, and a digest of everything the script can change.
fn run_all(script: &Script, memory: &Memory, limit: usize) {
    for group in (0..script.group_count()).filter_map(|group| u16::try_from(group).ok()) {
        let mut host = EmulatedHost::new(memory.clone());
        let mut state = host.script_state();
        state.segment = script.group_start(group).unwrap_or_default();

        let mut engine = Engine {
            script,
            state: &mut state,
            host: &mut host,
        };
        let mut count = 0;
        let outcome = loop {
            if count == limit {
                break "limit".to_owned();
            }

            count += 1;
            match engine.step() {
                Ok(step) => match step.next {
                    Next::Segment(_) => {}
                    Next::Scene { route, .. } => break format!("scene:{route}"),
                    Next::Stop => break "stop".to_owned(),
                },
                Err(_) => break "fault".to_owned(),
            }
        };

        println!(
            "{group} {outcome} {count} {} {:08x}",
            state.segment,
            host.digest(&state)
        );
    }
}
