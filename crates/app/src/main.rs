//! Runs the game, with its debugger on a local web page.

mod audio;
mod display;
mod names;
mod settings;
mod storage;
mod window;

use std::{
    error::Error,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::Parser;
use perihelion_debugger::{Session, serve};
use perihelion_game::{Dice, Game, GameData};
use perihelion_rom::Rom;
use perihelion_script::Phrasing;

use crate::{audio::Audio, settings::SettingsFile, storage::Storage};

#[derive(Debug, Parser)]
#[command(about)]
struct Arguments {
    /// Path to the ROM image.
    #[arg(long, env = "PERIHELION_ROM")]
    rom: PathBuf,
    /// Directory with names, in `script-group-names-en.txt`, `scene_names.json`, and
    /// `record-names-en.json`.
    #[arg(long, env = "PERIHELION_NAMES")]
    names: Option<PathBuf>,
    /// Address at which the debugger can be opened.
    #[arg(long, default_value = "127.0.0.1:7270")]
    address: SocketAddr,
    /// File with the saves, as emulators keep it. There is one for the current user by default.
    #[arg(long, env = "PERIHELION_SAVE")]
    save: Option<PathBuf>,
    /// Starts at the title screen, without the logos before it.
    #[arg(long)]
    title: bool,
    /// Serve the debugger only, without a window to play in. Nothing is saved to the file.
    #[arg(long)]
    headless: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let rom = Arc::new(Rom::open(&arguments.rom)?);
    let data = GameData::load(Arc::clone(&rom))?;

    let mut phrasing = Phrasing::new(&data.script, data.variables.clone(), data.speakers.clone());
    if let Some(directory) = &arguments.names {
        names::translate(&mut phrasing, directory)?;
    }

    let path = arguments
        .save
        .or_else(storage::default_path)
        .ok_or("there is no place for saves, so --save has to give one")?;
    let storage =
        Storage::open(path).map_err(|problem| format!("The saves cannot be read: {problem}"))?;

    let data = Arc::new(data);
    let card = Arc::clone(storage.card());
    let settings = SettingsFile::open();
    let start = if arguments.title || settings.settings().skips_logos {
        Game::at_title
    } else {
        Game::new
    };
    let game = start(&data, card, throw_dice());
    let session = Session::new(Arc::clone(&data), phrasing, game);
    let session = Arc::new(Mutex::new(session));

    println!("Saves are in {}", storage.path().display());
    println!("The debugger is at http://{}/", arguments.address);
    if arguments.headless {
        serve(&session, arguments.address)?;
        return Ok(());
    }

    let served = Arc::clone(&session);
    thread::spawn(move || {
        if let Err(problem) = serve(&served, arguments.address) {
            eprintln!("The debugger cannot be served: {problem}");
        }
    });

    let audio = Audio::open(rom).map_err(|problem| format!("There is no sound: {problem}"));
    window::open(session, data, storage, settings, audio)
}

/// Returns random numbers that are different every time the program starts.
fn throw_dice() -> Dice {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();

    Dice {
        state: u64::from(time.subsec_nanos()) ^ time.as_secs(),
    }
}
