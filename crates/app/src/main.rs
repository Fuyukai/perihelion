//! Runs the game, with its debugger on a local web page.

mod names;
mod window;

use std::{
    error::Error,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};

use clap::Parser;
use perihelion_debugger::{Session, serve};
use perihelion_game::GameData;
use perihelion_rom::Rom;
use perihelion_script::Phrasing;

#[derive(Debug, Parser)]
#[command(about)]
struct Arguments {
    /// Path to the ROM image.
    #[arg(long, env = "PERIHELION_ROM")]
    rom: PathBuf,
    /// Directory with translated names, in `script-group-names-en.txt` and `scene_names.json`.
    #[arg(long, env = "PERIHELION_NAMES")]
    names: Option<PathBuf>,
    /// Address at which the debugger can be opened.
    #[arg(long, default_value = "127.0.0.1:7270")]
    address: SocketAddr,
    /// Serve the debugger only, without a window to play in.
    #[arg(long)]
    headless: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let data = GameData::load(Rom::open(&arguments.rom)?)?;

    let mut labels = data.script.labels().clone();
    if let Some(directory) = &arguments.names {
        names::translate(&mut labels, directory)?;
    }

    let phrasing = Phrasing {
        variables: data.variables.clone(),
        speakers: data.speakers.clone(),
        labels,
    };
    let data = Arc::new(data);
    let session = Arc::new(Mutex::new(Session::new(Arc::clone(&data), phrasing)));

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

    window::open(session, data)
}
