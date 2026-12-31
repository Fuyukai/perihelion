//! Runs the game in a window or on a local web page, which can also have its debugger.

// Windows would open a terminal next to the game otherwise.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod album;
mod annotations;
#[cfg(feature = "browser")]
mod browser;
mod files;
mod server;
mod settings;
#[cfg(feature = "browser")]
mod site;
mod storage;
mod terminal;

use std::{
    error::Error,
    fs::File,
    io::Write,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use clap::{ArgGroup, Parser, builder::FalseyValueParser};
use eframe::{egui::ViewportBuilder, icon_data::from_png_bytes};
use perihelion_game::Dice;
use perihelion_rom::{Rom, find_rom};
use perihelion_window::{Audio, Setup, Start, Window, first_size};

use crate::{album::Album, files::Files, settings::SettingsFile, storage::Storage};

#[derive(Debug, Parser)]
#[command(about, group = ArgGroup::new("page").multiple(true))]
struct Arguments {
    /// Path to the ROM image. Without it, the first one of the game in the current directory is used.
    #[arg(long, env = "PERIHELION_ROM")]
    rom: Option<PathBuf>,
    /// Serve the debugger, a web page that shows what the game is doing.
    #[arg(long, group = "page")]
    debugger: bool,
    /// Address of the web page, with the debugger or the game.
    #[arg(long, default_value = "127.0.0.1:7270", requires = "page")]
    address: SocketAddr,
    /// File with the saves, as emulators keep it. There is one for the current user by default.
    #[arg(long, env = "PERIHELION_SAVE")]
    save: Option<PathBuf>,
    /// Directory for screenshots. By default, it is `Pictures/Perihelion` of the current user.
    #[arg(long, env = "PERIHELION_SCREENSHOTS")]
    screenshots: Option<PathBuf>,
    /// Directory with the source of the scripts, whose names and comments the debugger shows. Without it,
    /// `script-source` in the current directory is used if it is there.
    #[arg(long, env = "PERIHELION_SCRIPTS")]
    scripts: Option<PathBuf>,
    /// Starts at the title screen, without the logos before it.
    #[arg(long)]
    title: bool,
    /// Prints what scripts wanted to print for the developers, which the original skips.
    #[arg(long, env = "PERIHELION_DEBUG_PRINT", value_parser = FalseyValueParser::new())]
    debug_print: bool,
    /// File to write how long each part of the work for a picture takes to, as a table with commas.
    #[arg(long, value_name = "FILE")]
    times: Option<PathBuf>,
    /// Serve the debugger only, without a window to play in. Nothing is saved to the file.
    #[arg(long, group = "page")]
    headless: bool,
    /// Play in a web browser instead of in a window. With --debugger, both are on one page.
    #[cfg(feature = "browser")]
    #[arg(long, group = "page", conflicts_with = "headless")]
    browser: bool,
    /// Write the game without its debugger to a directory, as a web page for any server, and do nothing else.
    #[cfg(feature = "browser")]
    #[arg(long, value_name = "DIRECTORY")]
    export: Option<PathBuf>,
}

/// The picture of the program, which its window has as well.
const ICON: &[u8] = include_bytes!("../icon/icon.png");

fn main() -> ExitCode {
    terminal::open();
    let arguments = match Arguments::try_parse() {
        Ok(arguments) => arguments,
        Err(answer) => {
            terminal::answer(&answer);
            answer.exit();
        }
    };

    match run(arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            terminal::report(&problem.to_string());
            ExitCode::FAILURE
        }
    }
}

/// Runs the game as the arguments say, until it is closed.
fn run(arguments: Arguments) -> Result<(), Box<dyn Error>> {
    #[cfg(feature = "browser")]
    if let Some(directory) = arguments.export {
        site::write(&directory)?;
        println!("The page is in {}", directory.display());
        return Ok(());
    }

    let path = match arguments.rom {
        Some(path) => path,
        None => find_rom(Path::new("."))?.ok_or(
            "There is no ROM of the game here (USA or Europe, with a name that ends in .nds). --rom can name one.",
        )?,
    };
    let rom = Rom::open(&path).map_err(|problem| format!("{}: {problem}", path.display()))?;
    let rom = Arc::new(rom);
    println!("The ROM is {}", path.display());

    let path = arguments
        .save
        .or_else(storage::default_path)
        .ok_or("there is no place for saves, so --save has to give one")?;
    let storage =
        Storage::open(path).map_err(|problem| format!("The saves cannot be read: {problem}"))?;
    println!("Saves are in {}", storage.path().display());

    let directory = arguments
        .screenshots
        .or_else(album::default_directory)
        .ok_or("there is no place for screenshots, so --screenshots has to give one")?;
    let files = Files {
        storage,
        settings: SettingsFile::open(),
        album: Album { directory },
    };
    let mut start = Start {
        settings: files.settings.settings().clone(),
        at_title: arguments.title,
        is_alone: !arguments.debugger && !arguments.headless,
        ..Start::default()
    };
    let data = Arc::new(start.data(Arc::clone(&rom))?);
    start.annotations = annotations::read(arguments.scripts, &data)?;

    #[cfg(feature = "browser")]
    if arguments.browser {
        println!("The game is at http://{}/", arguments.address);
        browser::serve(arguments.address, &rom, files, start)?;
        return Ok(());
    }

    let card = Arc::clone(files.storage.card());
    let mut session = start.session(&data, card, throw_dice())?;
    session.prints_debug = arguments.debug_print;
    let session = Arc::new(Mutex::new(session));

    if !start.is_alone {
        println!("The debugger is at http://{}/", arguments.address);
    }
    if arguments.headless {
        server::serve(&session, arguments.address)?;
        return Ok(());
    }
    if arguments.debugger {
        let served = Arc::clone(&session);
        thread::spawn(move || {
            if let Err(problem) = server::serve(&served, arguments.address) {
                eprintln!("The debugger cannot be served: {problem}");
            }
        });
    }

    let times = arguments.times.map(File::create).transpose();
    let times = times.map_err(|problem| format!("The times cannot be written: {problem}"))?;
    let setup = Setup {
        session,
        data,
        settings: start.settings,
        states: files
            .storage
            .states()
            .map_err(|problem| format!("The save states cannot be read: {problem}"))?,
        keeper: Box::new(files),
        audio: Audio::open(rom).map_err(|problem| format!("There is no sound: {problem}")),
        times: times.map(|file| Box::new(file) as Box<dyn Write>),
    };
    open(setup)
}

/// Opens the window, and waits until it is closed.
fn open(setup: Setup) -> Result<(), Box<dyn Error>> {
    let native = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size(first_size(&setup.settings))
            .with_icon(from_png_bytes(ICON)?),
        ..Default::default()
    };

    eframe::run_native(
        "Perihelion",
        native,
        Box::new(|creation| match Window::new(creation, setup) {
            Ok(window) => Ok(Box::new(window)),
            Err(problem) => Err(problem.to_string().into()),
        }),
    )?;
    Ok(())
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
