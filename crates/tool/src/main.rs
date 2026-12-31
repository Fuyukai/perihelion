//! Command-line access to the game's scripts.

mod battle;
mod blueprints;
mod boot;
mod config;
mod crew;
mod dialogue;
mod edit;
mod emulated;
mod encounter;
mod export;
mod fight;
mod fighters;
mod formation;
mod gates;
mod geometry;
mod help;
mod library;
mod modules;
mod port;
mod ranking;
mod recording;
mod results;
mod saves;
mod ship_menu;
mod sound;
mod source;
mod status;
mod title;
mod title_menu;
mod travel;
mod weapons;

use std::{
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use clap::{Args, Parser, Subcommand};
use perihelion_film::Film;
use perihelion_game::GameData;
use perihelion_patches::{Patcher, balance_fixes, fixes};
use perihelion_rom::Rom;
use perihelion_savestate::Memory;
use perihelion_script::{
    Engine, Index, Listing, Next, Phrasing, Scene, Script, Source, SpeakerNames, VariableNames,
};

use crate::emulated::EmulatedHost;

/// The file with the scripts.

#[derive(Debug, Parser)]
#[command(about)]
struct Arguments {
    /// Path to the ROM image.
    #[arg(long, env = "PERIHELION_ROM")]
    rom: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Debug, Args)]
struct Travel {
    /// melonDS save state from just before the scene.
    state: PathBuf,
    /// Trace written by `map_trace.py`, `navi_trace.py`, `port_trace.py`, `save_trace.py`,
    /// `title_trace.py`, `menu_trace.py`, `config_trace.py`, `library_trace.py`,
    /// `shipmenu_trace.py`, `formation_trace.py`, `plan_trace.py`, `crew_trace.py`,
    /// `modules_trace.py`, `weapons_trace.py`, or `fighters_trace.py` in `autodocs/tools`.
    trace: PathBuf,
    /// Directory that receives the screen that each pass draws.
    #[arg(long)]
    pictures: Option<PathBuf>,
    /// Recording of the commands that the original sent, from the same start.
    #[arg(long)]
    recording: Option<String>,
    /// Save state of the original from after the scene, whose variables and tables are
    /// compared with ours. This does not work for the scenes along a route.
    #[arg(long)]
    after: Option<PathBuf>,
    /// Passes that the original took to use its card.
    #[arg(long, default_value_t = 0)]
    delay: u32,
    /// File that receives what the scene asks to hear, as `sound_trace.py` writes it.
    #[arg(long)]
    sounds: Option<PathBuf>,
}

impl Travel {
    /// Replays the trace in one of the scenes.
    fn replay(&self, rom: Rom, scene: Scene) -> Result<(), Box<dyn Error>> {
        let replay = travel::Replay {
            scene,
            state: &self.state,
            trace: &self.trace,
            pictures: self.pictures.as_deref(),
            recording: self.recording.as_deref(),
            after: self.after.as_deref(),
            delay: self.delay,
            sounds: self.sounds.as_deref(),
        };

        let data = GameData::load(Arc::new(rom))?;
        match scene {
            Scene::Spaceport => port::run(&replay, &data),
            Scene::Save => saves::run(&replay, &data),
            Scene::Title => title::run(&replay, &data),
            Scene::TitleMenu => title_menu::run(&replay, &data),
            Scene::Config => config::run(&replay, &data),
            Scene::Status => status::run(&replay, &data),
            Scene::Help => help::run(&replay, &data),
            Scene::Ranking => ranking::run(&replay, &data),
            Scene::Library => library::run(&replay, &data),
            Scene::ShipMenu => ship_menu::run(&replay, &data),
            Scene::Formation => formation::run(&replay, &data),
            Scene::Plan => blueprints::run(&replay, &data),
            Scene::CrewEdit => crew::run(&replay, &data),
            Scene::ShipEdit => modules::run(&replay, &data),
            Scene::WeaponEdit => weapons::run(&replay, &data),
            Scene::FighterEdit => fighters::run(&replay, &data),
            Scene::Map4 => gates::run(&replay, &data),
            Scene::Encounter => encounter::run(&replay, &data),
            Scene::Game => fight::run(&replay, &data),
            Scene::Result => results::run(&replay, &data),
            _ => replay.run(&data),
        }
    }
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Writes a ROM with the fixes for the game's scripts, which works in emulators and on a DS.
    Patch {
        /// File that receives the ROM.
        output: PathBuf,
        /// Also fixes bugs that make the game harder or easier.
        #[arg(long)]
        balance: bool,
    },
    /// Prints a readable listing of script groups.
    Show {
        /// Group numbers, in decimal or prefixed hexadecimal.
        #[arg(required = true, value_parser = parse_group)]
        groups: Vec<u16>,
        /// Writes them as programs, with blocks in place of most jumps.
        #[arg(long)]
        source: bool,
    },
    /// Prints what the options of choices change until their scene ends.
    Choices {
        /// Numbers of the segments with the choices, or none for all of them.
        segments: Vec<usize>,
    },
    #[command(flatten)]
    Source(source::Action),
    /// Serves a page to read the source of the scripts, and to name and comment things in it.
    Edit(edit::Edit),
    /// Prints all scripts as JSON, for programs that search them.
    Export,
    /// Prints where scripts set, test, and read variables, with one place on each line.
    Uses {
        /// Names of the variables, or none for all of them.
        names: Vec<String>,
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
        /// The text belongs to the database, so that its cutscene repeats.
        #[arg(long)]
        repeats: bool,
        /// Recording of the commands that the original sent during the trace, to compare
        /// with ours. This is what `geometry` was given in the script of
        /// `autodocs/tools/melon`.
        #[arg(long)]
        recording: Option<String>,
        /// File that receives what the scene asks to hear, as `sound_trace.py` writes it.
        #[arg(long)]
        sounds: Option<PathBuf>,
    },
    /// Replays a trace of the original's star map, for comparison.
    Map(Travel),
    /// Replays a trace of the original's voyage scene, for comparison.
    Voyage(Travel),
    /// Replays a trace of the original's space port, for comparison.
    Port(Travel),
    /// Replays a trace of the original's list of saves, for comparison.
    Saves(Travel),
    /// Replays a trace of the original's screen before a battle, for comparison.
    Encounter(Travel),
    /// Replays a trace of the original's battle scene, for comparison.
    Fight(Travel),
    /// Replays a trace of the original's screen after a battle, for comparison.
    Results(Travel),
    /// Replays a trace of the original's title screen, for comparison.
    Title(Travel),
    /// Replays a trace of the original's title menu, for comparison.
    Menu(Travel),
    /// Replays a trace of the original's settings, for comparison.
    Config(Travel),
    /// Replays a trace of the original's overview of the player's progress, for comparison.
    Status(Travel),
    /// Replays a trace of the original's help, for comparison.
    Explain(Travel),
    /// Replays a trace of the original's ranking of fleets, for comparison.
    Ranking(Travel),
    /// Replays a trace of the original's database, for comparison.
    Library(Travel),
    /// Replays a trace of the original's shipyard, for comparison.
    Yard(Travel),
    /// Replays a trace of the original's screen for arranging the fleet, for comparison.
    Formation(Travel),
    /// Replays a trace of the original's shop for blueprints, for comparison.
    Plan(Travel),
    /// Replays a trace of the original's screen for giving people posts, for comparison.
    Crew(Travel),
    /// Builds modules into a ship as in a save state, and compares each pass with the original.
    Modules(Travel),
    /// Changes the weapons of a ship as in a save state, and compares each pass with the original.
    Weapons(Travel),
    /// Changes the fighters of a ship as in a save state, and compares each pass with the original.
    Fighters(Travel),
    /// Replays a trace of the original's map of the galaxy, for comparison.
    Gates(Travel),
    /// Turns the console on, and plays the logos and what follows, for comparison.
    Boot(boot::Boot),
    /// Runs the rules of a battle from a trace of the original, for comparison.
    Battle {
        /// melonDS save state from which the trace was recorded.
        state: PathBuf,
        /// What the script in `autodocs/battle.md` printed.
        trace: PathBuf,
    },
    /// Draws recorded geometry commands, and compares the pictures with the original's.
    Geometry {
        /// What `geometry` was given in the script of `autodocs/tools/melon`.
        prefix: String,
        /// Directory that receives our pictures.
        #[arg(long)]
        pictures: Option<PathBuf>,
    },
    /// Decodes a film, for a look or a comparison.
    Film {
        /// Path in the ROM, such as `/data/Movie/MOB.mo`.
        path: String,
        /// File that receives all of its pictures, with three bytes for each pixel.
        #[arg(long)]
        pictures: Option<PathBuf>,
        /// File that receives its sound, with two bytes for each sample.
        #[arg(long)]
        sound: Option<PathBuf>,
    },
    /// Plays music and sounds into files, for comparison.
    Sound {
        /// What to play, such as `music=14`, `effect=20`, or `recording=00001`. A time in
        /// samples can come first, as in `32768:stop-music=20`.
        #[arg(required = true)]
        cues: Vec<sound::Cue>,
        /// Samples to play, of which a second has 32768.
        #[arg(long, default_value_t = 327_680)]
        length: usize,
        /// Start of the names of the files: `PREFIXmix` with the samples, and `PREFIXlog`
        /// with what the channels did.
        #[arg(long)]
        out: String,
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

fn main() -> ExitCode {
    let Err(problem) = run() else {
        return ExitCode::SUCCESS;
    };
    eprintln!("Error: {problem}");
    ExitCode::FAILURE
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    if let Action::Edit(edit) = arguments.action {
        return edit.serve(&arguments.rom);
    }

    let rom = Rom::open(&arguments.rom)?;
    if let Action::Patch { output, balance } = arguments.action {
        return patch(&rom, &output, balance);
    }
    let script = Script::parse(rom.file(GameData::SCRIPT)?.to_vec())?;
    let names = VariableNames::parse(rom.file("/data/Event/SpaceShip.h")?);

    match arguments.action {
        Action::Choices { segments } => {
            print_choices(&script, &phrasing(&rom, &script, names)?, &segments);
        }
        Action::Show { groups, source } => {
            let phrasing = phrasing(&rom, &script, names)?;

            for group in groups {
                match Source::new(&script, &phrasing, group).filter(|_| source) {
                    Some(source) => println!("group {}\n{source}", phrasing.group(group)),
                    None => println!("{}", Listing::new(&script, &phrasing, group)),
                }
            }
        }
        Action::Source(action) => {
            let phrasing = phrasing(&rom, &script, names)?;
            action.run(&script, &phrasing)?;
        }
        Action::Edit(_) | Action::Patch { .. } => {}
        Action::Export => println!("{}", export::export(&script, &names)),
        Action::Uses { names: wanted } => print_uses(&script, &names, &wanted),
        Action::Dialogue {
            trace,
            segment,
            pictures,
            clock,
            dice,
            repeats,
            recording,
            sounds,
        } => {
            let data = GameData::load(Arc::new(rom))?;
            let replay = dialogue::Replay {
                trace: &trace,
                segment,
                clock,
                dice,
                shows_record: repeats,
                pictures: pictures.as_deref(),
                recording: recording.as_deref(),
                sounds: sounds.as_deref(),
            };
            replay.run(&data)?;
        }
        Action::Map(travel) => travel.replay(rom, Scene::Map3)?,
        Action::Voyage(travel) => travel.replay(rom, Scene::Navi)?,
        Action::Port(travel) => travel.replay(rom, Scene::Spaceport)?,
        Action::Saves(travel) => travel.replay(rom, Scene::Save)?,
        Action::Encounter(travel) => travel.replay(rom, Scene::Encounter)?,
        Action::Fight(travel) => travel.replay(rom, Scene::Game)?,
        Action::Results(travel) => travel.replay(rom, Scene::Result)?,
        Action::Title(travel) => travel.replay(rom, Scene::Title)?,
        Action::Menu(travel) => travel.replay(rom, Scene::TitleMenu)?,
        Action::Config(travel) => travel.replay(rom, Scene::Config)?,
        Action::Status(travel) => travel.replay(rom, Scene::Status)?,
        Action::Explain(travel) => travel.replay(rom, Scene::Help)?,
        Action::Ranking(travel) => travel.replay(rom, Scene::Ranking)?,
        Action::Library(travel) => travel.replay(rom, Scene::Library)?,
        Action::Yard(travel) => travel.replay(rom, Scene::ShipMenu)?,
        Action::Formation(travel) => travel.replay(rom, Scene::Formation)?,
        Action::Plan(travel) => travel.replay(rom, Scene::Plan)?,
        Action::Crew(travel) => travel.replay(rom, Scene::CrewEdit)?,
        Action::Modules(travel) => travel.replay(rom, Scene::ShipEdit)?,
        Action::Weapons(travel) => travel.replay(rom, Scene::WeaponEdit)?,
        Action::Fighters(travel) => travel.replay(rom, Scene::FighterEdit)?,
        Action::Gates(travel) => travel.replay(rom, Scene::Map4)?,
        Action::Boot(boot) => boot.run(&GameData::load(Arc::new(rom))?)?,
        Action::Battle { state, trace } => {
            battle::run(&Arc::new(GameData::load(Arc::new(rom))?), &state, &trace)?;
        }
        Action::Geometry { prefix, pictures } => geometry::compare(&prefix, pictures.as_deref())?,
        Action::Film {
            path,
            pictures,
            sound,
        } => decode_film(rom.file(&path)?, pictures.as_deref(), sound.as_deref())?,
        Action::Sound { cues, length, out } => sound::run(rom, &cues, length, &out)?,
        Action::RunAll { state, limit } => run_all(&script, &Memory::open(&state)?, limit),
    }

    Ok(())
}

/// Writes a ROM with the fixes for the scripts, or fails if one does not fit.
fn patch(rom: &Rom, output: &Path, balance: bool) -> Result<(), Box<dyn Error>> {
    let mut wanted = fixes()?;
    if balance {
        wanted.extend(balance_fixes()?);
    }

    let mut patcher = Patcher::new(rom.file(GameData::SCRIPT)?);
    for fix in wanted {
        let added = patcher.add(&fix);
        added.map_err(|problem| format!("{}: {problem}", fix.name))?;
        println!("{}", fix.title);
    }

    fs::write(output, rom.with_file(GameData::SCRIPT, &patcher.finish())?)?;
    println!("The ROM is {}", output.display());
    Ok(())
}

/// Collects the names for what is in the scripts.
fn phrasing(rom: &Rom, script: &Script, names: VariableNames) -> Result<Phrasing, Box<dyn Error>> {
    let speakers = SpeakerNames::read(|address| rom.program(address))
        .ok_or("the ROM has no table of speaker names")?;
    Ok(Phrasing::new(script, names, speakers)?)
}

/// Prints the outlook of the wanted choices, or of all if none are named.
fn print_choices(script: &Script, phrasing: &Phrasing, wanted: &[usize]) {
    for (id, segment) in script.segments().iter().enumerate() {
        if !wanted.is_empty() && !wanted.contains(&id) {
            continue;
        }
        let Some(outlook) = script.outlook(id, &[]) else {
            continue;
        };

        let note = if outlook.is_complete {
            ""
        } else {
            ", incomplete"
        };
        println!("choice {id} in {}{note}", phrasing.group(segment.group));
        for (option, changes) in outlook.options.iter().enumerate() {
            println!("  option {option}");
            for change in changes {
                let certainty = if change.is_certain { "always" } else { "maybe" };
                let command = phrasing.command(&change.command);
                println!("    {certainty} {} {command}", change.sites[0].segment);
            }
        }
    }
}

/// Prints the uses of the wanted variables, or of all if none are named.
fn print_uses(script: &Script, names: &VariableNames, wanted: &[String]) {
    let index = Index::new(script);
    let count = u16::try_from(script.variables().len()).unwrap_or(u16::MAX);

    for id in 0..count {
        let name = names.get(id).unwrap_or_default();
        let Some(uses) = index.variable(id) else {
            continue;
        };
        if !wanted.is_empty() && !wanted.iter().any(|wanted| wanted == name) {
            continue;
        }

        let lists = [
            ("set", &uses.writes),
            ("tested", &uses.tests),
            ("read", &uses.reads),
        ];
        for (kind, sites) in lists {
            for site in sites {
                let group = script.segments()[site.segment].group;
                println!("{id} {name} {kind} {group:#x} {}", site.segment);
            }
        }
    }
}

/// Decodes every picture of a film, and its sound.
fn decode_film(
    file: &[u8],
    pictures: Option<&Path>,
    sound: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let mut film = Film::parse(file).ok_or("this is not a film")?;
    if let Some(sound) = sound {
        let samples = film.sound().ok_or("this film has no sound")?;
        println!("{} samples in a second", samples.rate);
        fs::write(
            sound,
            samples.flat_map(i16::to_le_bytes).collect::<Vec<_>>(),
        )?;
    }

    let mut output = pictures.map(File::create).transpose()?.map(BufWriter::new);

    for number in 0..film.length() {
        let picture = film
            .picture(number)
            .ok_or_else(|| format!("picture {number} is damaged"))?;
        let Some(output) = &mut output else {
            continue;
        };

        for colour in picture {
            output.write_all(&[0, 5, 10].map(|shift| ((colour >> shift & 31) << 3) as u8))?;
        }
    }

    let [width, height] = film.size;
    println!("{} pictures of {width} by {height}", film.length());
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
